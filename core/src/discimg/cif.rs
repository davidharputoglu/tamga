//! CIF (Easy CD Creator, Adaptec / Roxio) : un fichier « RIFF » avec un bloc « disc » (sessions et
//! pistes) et un bloc « ofs  » (position des données de chaque piste).

use super::{Mode, Seg, Track};
use anyhow::{anyhow, bail, Result};
use std::path::Path;

fn le16(b: &[u8], at: usize) -> Result<u64> {
    b.get(at..at + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u64).ok_or_else(|| anyhow!("err.discimg_damaged"))
}
fn le32(b: &[u8], at: usize) -> Result<u64> {
    b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as u64).ok_or_else(|| anyhow!("err.discimg_damaged"))
}

pub fn parse(path: &Path) -> Result<super::Layout> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(path)?;
    let total = f.metadata()?.len();
    let mut h = [0u8; 12];
    f.read_exact(&mut h).map_err(|_| anyhow!("err.discimg_unknown"))?;
    if &h[0..4] != b"RIFF" || &h[8..12] != b"imag" {
        bail!("err.discimg_unknown");
    }
    // Blocs « RIFF » à la suite : on garde « disc » et « ofs  ».
    let (mut disc, mut ofs) = (None, None);
    let mut pos = 0u64;
    while pos + 12 <= total {
        f.seek(SeekFrom::Start(pos))?;
        f.read_exact(&mut h)?;
        if &h[0..4] != b"RIFF" {
            bail!("err.discimg_damaged");
        }
        let len = le32(&h, 4)?.saturating_sub(4);
        let at = pos + 12;
        if &h[8..12] == b"disc" {
            disc = Some((at, len));
        } else if &h[8..12] == b"ofs " {
            ofs = Some((at, len));
        }
        pos = at + len + (len & 1);
    }
    let read = |f: &mut std::fs::File, (at, len): (u64, u64)| -> Result<Vec<u8>> {
        let mut v = vec![0u8; len as usize];
        f.seek(SeekFrom::Start(at))?;
        f.read_exact(&mut v)?;
        Ok(v)
    };
    let ofs = read(&mut f, ofs.ok_or_else(|| anyhow!("err.discimg_damaged"))?)?;
    let disc = read(&mut f, disc.ok_or_else(|| anyhow!("err.discimg_damaged"))?)?;
    // Positions : après 8 octets, le nombre d'entrées, puis des entrées de 22 octets.
    let n = le16(&ofs, 8)? as usize;
    let mut places = Vec::with_capacity(n);
    for i in 0..n {
        let e = ofs.get(10 + i * 22..10 + i * 22 + 22).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
        if &e[0..4] != b"RIFF" {
            bail!("err.discimg_damaged");
        }
        // Longueur et position comptent les 4 octets du genre du bloc.
        places.push((le32(e, 12)? + 4, le32(e, 4)?.saturating_sub(4)));
    }
    // Description du disque : après 8 octets ; chaque partie commence par sa longueur.
    let mut at = 8usize;
    let dd_len = le16(&disc, at)? as usize;
    let sessions = le16(&disc, at + 2)?;
    at += dd_len;
    let mut tracks = Vec::new();
    let mut counter = 0usize;
    let mut prev_audio: Option<bool> = None;
    for s in 0..sessions {
        let sd_len = le16(&disc, at)? as usize;
        let n_tracks = le16(&disc, at + 2)?;
        at += sd_len;
        for i in 0..n_tracks {
            let td = &disc.get(at..).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
            let td_len = le16(td, 0)? as usize;
            let sectors = le32(td, 4)?.max(300);
            let ty = le16(td, 10)?;
            let (mode, size, lead) = match ty {
                0 => (Mode::Audio, 2352, 0),
                1 => (Mode::Mode1, 2048, 0),
                // Mode 2 forme 1 : 8 octets de sous-en-tête avant les 2048 octets.
                2 => (Mode::Mode2Form1, 2056, 8),
                _ => bail!("err.discimg_unsupported: CIF {ty}"),
            };
            let (offset, len) = *places.get(counter).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
            counter += 1;
            if sectors * size > len {
                bail!("err.discimg_damaged");
            }
            let mut t = Track::new(tracks.len() as u32 + 1, s as u32 + 1, mode, 0);
            t.lead = lead;
            t.segs.push(Seg::File { path: path.to_path_buf(), offset, bytes: sectors * size, big_endian: false });
            // Pause de 2 s au début d'une session (sauf le disque) et entre musique et données.
            let audio = mode.is_audio();
            if (i == 0 && !tracks.is_empty()) || prev_audio.is_some_and(|p| p != audio) {
                t.zero_pregap = 150;
            }
            if audio {
                let isrc: String = td.get(24 + 205..24 + 217).unwrap_or(&[]).iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
                if isrc.len() == 12 {
                    t.isrc = Some(isrc);
                }
            }
            prev_audio = Some(audio);
            tracks.push(t);
            at += td_len;
        }
    }
    Ok(super::Layout { format: "cif", tracks, catalog: None })
}

#[cfg(test)]
pub mod tests {
    /// Un .cif d'essai : pistes (genre, secteurs, données).
    pub fn make(tracks: &[(u16, u32, Vec<u8>)]) -> Vec<u8> {
        let riff = |kind: &[u8], body: &[u8]| {
            let mut v = b"RIFF".to_vec();
            v.extend(((body.len() + 4) as u32).to_le_bytes());
            v.extend(kind);
            v.extend(body);
            if body.len() % 2 == 1 {
                v.push(0);
            }
            v
        };
        let mut disc = vec![0u8; 8];
        let mut dd = vec![0u8; 16];
        dd[0..2].copy_from_slice(&16u16.to_le_bytes());
        dd[2..4].copy_from_slice(&1u16.to_le_bytes());
        dd[4..6].copy_from_slice(&(tracks.len() as u16).to_le_bytes());
        disc.extend(dd);
        let mut sd = vec![0u8; 18];
        sd[0..2].copy_from_slice(&18u16.to_le_bytes());
        sd[2..4].copy_from_slice(&(tracks.len() as u16).to_le_bytes());
        disc.extend(sd);
        for (ty, sectors, _) in tracks {
            let len = if *ty == 0 { 24 + 269 + 1 } else { 24 + 272 };
            let mut td = vec![0u8; len];
            td[0..2].copy_from_slice(&(len as u16).to_le_bytes());
            td[4..8].copy_from_slice(&sectors.to_le_bytes());
            td[10..12].copy_from_slice(&ty.to_le_bytes());
            disc.extend(td);
        }
        let mut out = riff(b"imag", &[0u8; 8]);
        let disc_block = riff(b"disc", &disc);
        // Les données des pistes viennent après « disc » et « ofs  » : positions calculées d'avance.
        let ofs_len = 12 + 10 + tracks.len() * 22;
        let mut at = out.len() + disc_block.len() + ofs_len + (ofs_len % 2);
        let mut ofs = vec![0u8; 8];
        ofs.extend((tracks.len() as u16).to_le_bytes());
        let mut data = Vec::new();
        for (ty, _, d) in tracks {
            let mut e = b"RIFF".to_vec();
            e.extend(((d.len() + 4) as u32).to_le_bytes());
            e.extend(if *ty == 0 { b"adio" } else { b"info" });
            e.extend(((at + 8) as u32).to_le_bytes());
            e.extend([0u8; 6]);
            ofs.extend(e);
            let block = riff(if *ty == 0 { b"adio" } else { b"info" }, d);
            at += block.len();
            data.extend(block);
        }
        out.extend(disc_block);
        out.extend(riff(b"ofs ", &ofs));
        out.extend(data);
        out
    }
}
