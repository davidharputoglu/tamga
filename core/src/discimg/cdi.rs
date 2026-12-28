//! CDI (DiscJuggler, souvent pour les jeux Dreamcast). La description est à la fin du fichier ; les
//! secteurs de toutes les pistes sont à la suite au début, prégaps compris.

use super::{Mode, Seg, Track};
use anyhow::{anyhow, bail, Result};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Lecture pas à pas de la description.
struct Cur<'a> {
    d: &'a [u8],
    at: usize,
}

impl Cur<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8]> {
        let s = self.d.get(self.at..self.at + n).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
        self.at += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u64> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]) as u64)
    }
    fn u32(&mut self) -> Result<u64> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes(b.try_into().unwrap()) as u64)
    }
    /// Marque de début d'une piste (« FF FF 00 00 01 00 00 00 FF FF FF FF ») ; certaines versions de
    /// DiscJuggler mettent 8 octets avant.
    fn mark(&mut self) -> Result<()> {
        const M: [u8; 10] = [0, 0, 1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF];
        let ok = |at: usize| self.d.get(at + 2..at + 12).is_some_and(|s| s == M);
        if !ok(self.at) && ok(self.at + 8) {
            self.at += 8;
        }
        if !ok(self.at) {
            bail!("err.discimg_damaged");
        }
        Ok(())
    }
    /// En-tête d'une piste ou du disque : marque, nom du fichier, champs fixes, genre de support.
    fn header(&mut self) -> Result<()> {
        self.mark()?;
        self.take(16)?;
        let name = self.u8()? as usize;
        self.take(name)?;
        self.take(29)?;
        self.u16()?;
        Ok(())
    }
}

pub fn parse(path: &Path) -> Result<super::Layout> {
    let mut f = std::fs::File::open(path)?;
    let len = f.metadata()?.len();
    if len < 8 {
        bail!("err.discimg_unknown");
    }
    let mut tail = [0u8; 8];
    f.seek(SeekFrom::End(-8))?;
    f.read_exact(&mut tail)?;
    let version = u32::from_le_bytes(tail[0..4].try_into().unwrap());
    let value = u32::from_le_bytes(tail[4..8].try_into().unwrap()) as u64;
    // Version 3.5 : taille de la description comptée depuis la fin ; 2 et 3 : position de la description.
    let start = match version {
        0x8000_0006 => len.checked_sub(value),
        0x8000_0004 | 0x8000_0005 => Some(value),
        _ => None,
    }
    .filter(|s| *s < len)
    .ok_or_else(|| anyhow!("err.discimg_unknown"))?;
    let mut d = Vec::new();
    f.seek(SeekFrom::Start(start))?;
    f.take(len - start).read_to_end(&mut d)?;
    let mut c = Cur { d: &d, at: 0 };
    let num_sessions = c.u8()? as usize;
    let mut tracks = Vec::new();
    let mut offset = 0u64;
    for s in 0..=num_sessions {
        // Bloc de session : 15 octets, le 2ᵉ est le nombre de pistes ; la dernière session est vide.
        let sb = c.take(15)?;
        let n = sb[1] as usize;
        if s == num_sessions || n == 0 {
            continue;
        }
        for _ in 0..n {
            c.header()?;
            let num_indices = c.u16()? as usize;
            let mut indices = Vec::with_capacity(num_indices);
            for _ in 0..num_indices {
                indices.push(c.u32()?);
            }
            let cdtext = c.u32()?;
            for _ in 0..cdtext {
                for _ in 0..18 {
                    let l = c.u8()? as usize;
                    c.take(l)?;
                }
            }
            c.take(2)?;
            let track_mode = c.u32()?;
            c.take(4)?;
            c.u32()?; // n° de session
            c.u32()?; // n° de piste
            c.u32()?; // début
            let length = c.u32()?;
            c.take(16)?;
            let read_mode = c.u32()?;
            let ctl = c.u32()?;
            c.take(9)?;
            let isrc: String = c.take(12)?.iter().take_while(|&&b| b != 0).map(|&b| b as char).collect();
            let isrc_ok = c.u32()? != 0;
            c.take(99)?;
            let (main, sub) = match read_mode {
                0 => (2048, 0),
                1 => (2336, 0),
                2 => (2352, 0),
                3 => (2352, 16),
                4 => (2352, 96),
                _ => bail!("err.discimg_unsupported: CDI {read_mode}"),
            };
            let mode = match (track_mode, main) {
                (0, _) => Mode::Audio,
                (1, 2048) => Mode::Mode1,
                (1, _) => Mode::Mode1Raw,
                (2, 2048) => Mode::Mode2Form1,
                (2, 2336) => Mode::Mode2,
                (2, _) => Mode::Mode2Raw,
                _ => bail!("err.discimg_unsupported: CDI {track_mode}"),
            };
            let block = main + sub;
            let mut t = Track::new(tracks.len() as u32 + 1, s as u32 + 1, mode, sub);
            t.segs.push(Seg::File { path: path.to_path_buf(), offset, bytes: length * block, big_endian: false });
            // Index : longueur de chacun ; le premier est le prégap (présent dans le fichier).
            t.pregap = indices.first().copied().unwrap_or(0).min(length);
            let mut at = 0;
            for l in indices.iter().skip(1).take(num_indices.saturating_sub(2)) {
                at += l;
                t.indexes.push(at);
            }
            t.preemph = ctl & 1 != 0;
            t.copy = ctl & 2 != 0;
            t.four_ch = ctl & 8 != 0;
            if isrc_ok && isrc.len() == 12 {
                t.isrc = Some(isrc);
            }
            offset += length * block;
            tracks.push(t);
        }
    }
    if offset > start + 4096 {
        bail!("err.discimg_damaged");
    }
    Ok(super::Layout { format: "cdi", tracks, catalog: None })
}

#[cfg(test)]
pub mod tests {
    /// Description d'une image CDI 3.5 d'essai : une session, pistes (genre, lecture, prégap, longueur).
    pub fn make(data: &[u8], tracks: &[(u32, u32, u32, u32)]) -> Vec<u8> {
        let mut d = vec![1u8];
        let mut session = vec![0u8; 15];
        session[1] = tracks.len() as u8;
        d.extend(&session);
        let header = |d: &mut Vec<u8>| {
            d.extend([0xFF, 0xFF, 0, 0, 1, 0, 0, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 2]);
            d.push(9);
            d.extend(b"essai.cdi");
            d.extend([0u8; 29]);
            d.extend(0x98u16.to_le_bytes());
        };
        for &(mode, read, pregap, length) in tracks {
            header(&mut d);
            d.extend(2u16.to_le_bytes());
            d.extend(pregap.to_le_bytes());
            d.extend((length - pregap).to_le_bytes());
            d.extend(0u32.to_le_bytes());
            d.extend([0u8; 2]);
            d.extend(mode.to_le_bytes());
            d.extend([0u8; 4]);
            d.extend(0u32.to_le_bytes());
            d.extend(0u32.to_le_bytes());
            d.extend(0u32.to_le_bytes());
            d.extend(length.to_le_bytes());
            d.extend([0u8; 16]);
            d.extend(read.to_le_bytes());
            d.extend(if mode == 0 { 0u32 } else { 4u32 }.to_le_bytes());
            d.extend([0u8; 9]);
            d.extend([0u8; 12]);
            d.extend(0u32.to_le_bytes());
            d.extend([0u8; 99]);
        }
        d.extend([0u8; 15]);
        header(&mut d);
        d.extend([0u8; 4 + 1 + 9 + 13 + 4 + 4 + 12]);
        let mut out = data.to_vec();
        let total = d.len() as u32 + 8;
        out.extend(&d);
        out.extend(0x8000_0006u32.to_le_bytes());
        out.extend(total.to_le_bytes());
        out
    }
}
