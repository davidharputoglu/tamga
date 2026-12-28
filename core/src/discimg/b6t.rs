//! BlindWrite 5 et 6 (.b5t, .b6t) : un fichier de description, les données à côté (.b00, .b01…).
//! Le format a été décrit par le programme libre CDEmu (libMirage) ; aucun code n'en est repris.

use super::{Layout, Mode, Seg, Track};
use anyhow::{anyhow, bail, Result};
use std::path::{Path, PathBuf};

const SIGN: &[u8; 16] = b"BWT5 STREAM SIGN";

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let s = self.b.get(self.at..self.at + n).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
        self.at += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u64> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()) as u64)
    }
    fn u32(&mut self) -> Result<u64> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()) as u64)
    }
    fn i32(&mut self) -> Result<i64> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().unwrap()) as i64)
    }
    fn skip(&mut self, n: u64) -> Result<()> {
        self.take(n as usize).map(|_| ())
    }
}

/// Un morceau de données : secteurs `start..start+sectors`, dans `file` à partir de `offset`.
struct Block {
    audio: bool,
    size: u64,
    offset: u64,
    start: i64,
    sectors: i64,
    file: PathBuf,
}

pub fn parse(path: &Path) -> Result<Layout> {
    let b = std::fs::read(path)?;
    if b.len() < 16 || &b[..16] != SIGN {
        bail!("err.discimg_unknown");
    }
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut r = Reader { b: &b, at: 16 };
    // Description du disque (112 octets).
    r.skip(32)?;
    let disc_type = r.u16()?;
    let num_sessions = r.u16()?;
    r.skip(12)?;
    let mcn_valid = r.u8()?;
    let mcn = String::from_utf8_lossy(r.take(13)?).trim_end_matches('\0').to_string();
    r.skip(2 + 16)?;
    let (pma, atip, cdtext, cd_info) = (r.u16()?, r.u16()?, r.u16()?, r.u16()?);
    let bca = r.u32()?;
    r.skip(12)?;
    let (dvd_structs, dvd_info) = (r.u32()?, r.u32()?);
    // 32 octets inconnus, le graveur utilisé (48), le nom du volume (32).
    r.skip(32 + 48 + 32)?;
    let (page_2a, unknown, _blocks_len, _sessions_len, _dpm) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?);
    r.skip(page_2a + unknown + pma + atip + cdtext + bca + dvd_structs)?;
    r.skip(if matches!(disc_type, 0x08..=0x0A) { cd_info } else { dvd_info })?;
    // Les morceaux de données.
    let num_blocks = r.u32()?;
    let drive_path = r.u32()?;
    r.skip(drive_path)?;
    let mut blocks = Vec::new();
    for _ in 0..num_blocks {
        let kind = r.u32()?;
        let bytes = r.u32()?;
        r.skip(16)?;
        let offset = r.u32()?;
        r.skip(12)?;
        let start = r.i32()?;
        let sectors = r.i32()?;
        let name_len = r.u32()? as usize;
        let wide: Vec<u16> = r.take(name_len)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        r.skip(4)?;
        let name = String::from_utf16_lossy(&wide).trim_end_matches('\0').to_string();
        if sectors <= 0 {
            continue;
        }
        // Fichier renommé avec l'image : même nom que le .b6t, même extension que l'original.
        let ext = Path::new(&name.replace('\\', "/")).extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        let file = super::find_file(dir, &name, Some(&path.with_extension(ext)));
        blocks.push(Block { audio: kind & 0x8000 != 0, size: bytes / sectors as u64, offset, start, sectors, file });
    }
    blocks.sort_by_key(|b| b.start);
    // Les sessions et leurs pistes.
    let mut tracks: Vec<Track> = Vec::new();
    for _ in 0..num_sessions {
        let session = r.u16()?;
        let entries = r.u8()?;
        r.skip(1 + 4 + 4 + 4)?;
        for _ in 0..entries {
            let e = r.take(64)?;
            let kind = e[0];
            if kind != 0 && kind != 6 {
                r.skip(8)?;
            }
            if kind == 0 {
                continue;
            }
            let ctl = e[10];
            let point = e[12] as u32;
            let pregap = u32::from_le_bytes(e[22..26].try_into().unwrap()) as u64;
            let start = i32::from_le_bytes(e[42..46].try_into().unwrap()) as i64;
            let length = i32::from_le_bytes(e[46..50].try_into().unwrap()) as i64;
            tracks.push(track(&blocks, kind, point, session as u32, ctl, pregap, start, length, tracks.is_empty())?);
        }
    }
    let catalog = (mcn_valid != 0 && !mcn.is_empty()).then_some(mcn);
    Ok(Layout { format: "b6t", tracks, catalog })
}

#[allow(clippy::too_many_arguments)]
fn track(blocks: &[Block], kind: u8, point: u32, session: u32, ctl: u8, pregap: u64, start: i64, length: i64, first: bool) -> Result<Track> {
    let end = start + length.max(0);
    let size = blocks.iter().find(|b| b.start < end && b.start + b.sectors > start).map(|b| b.size).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
    let (main, sub) = if size > 2352 { (2352, size - 2352) } else { (size, 0) };
    let mode = match (kind, main) {
        (1, 2352) => Mode::Audio,
        (2 | 6, 2048) => Mode::Mode1,
        (2, 2352) => Mode::Mode1Raw,
        (3, 2336) => Mode::Mode2,
        (4, 2048) => Mode::Mode2Form1,
        (5, 2324) => Mode::Mode2Form2,
        (3..=5, 2352) => Mode::Mode2Raw,
        _ => bail!("err.discimg_unsupported: B6T {kind}/{main}"),
    };
    let mut t = Track::new(point, session.max(1), mode, sub);
    t.preemph = ctl & 1 != 0;
    t.copy = ctl & 2 != 0;
    t.four_ch = ctl & 8 != 0;
    t.pregap = pregap;
    let mut s = start;
    while s < end {
        match blocks.iter().find(|b| s >= b.start && s < b.start + b.sectors) {
            Some(b) => {
                if b.size != size || b.audio != mode.is_audio() {
                    bail!("err.discimg_unsupported: B6T");
                }
                let n = (b.start + b.sectors).min(end) - s;
                let offset = b.offset + (s - b.start) as u64 * size;
                t.segs.push(Seg::File { path: b.file.clone(), offset, bytes: n as u64 * size, big_endian: false });
                s += n;
            }
            None => {
                // Pas de données ici : le début de la piste (prégap) n'est pas gardé, ou un trou.
                let next = blocks.iter().map(|b| b.start).filter(|&x| x > s).min().unwrap_or(end).min(end);
                let n = (next - s) as u64;
                if t.segs.is_empty() && n <= t.pregap {
                    t.pregap -= n;
                    // Les 2 secondes avant la première piste sont toujours là, sans être dans les fichiers.
                    t.zero_pregap += if first { n.saturating_sub(150) } else { n };
                } else {
                    t.segs.push(Seg::Zero { bytes: n * size });
                }
                s = next;
            }
        }
    }
    // Les 2 secondes avant la première piste, gardées dans le fichier : elles ne font pas partie de la piste.
    if first && t.pregap >= 150 {
        let mut cut = 150 * size;
        while cut > 0 && !t.segs.is_empty() {
            let (bytes, rest) = match &mut t.segs[0] {
                Seg::File { offset, bytes, .. } => {
                    let n = cut.min(*bytes);
                    *offset += n;
                    *bytes -= n;
                    (n, *bytes)
                }
                Seg::Zero { bytes } => {
                    let n = cut.min(*bytes);
                    *bytes -= n;
                    (n, *bytes)
                }
                _ => break,
            };
            cut -= bytes;
            if rest == 0 {
                t.segs.remove(0);
            }
        }
        t.pregap -= 150;
    }
    Ok(t)
}

#[cfg(test)]
pub mod tests {
    /// Un .b6t d'essai : piste 1 de données (2048, ou 2352 si `raw`), piste 2 de musique avec 2 s de
    /// prégap gardées ; les données dans `name` (données puis musique) ; `lead` : les 2 s avant la piste 1
    /// sont aussi dans le fichier (au début).
    pub fn make(data_sectors: i32, audio_sectors: i32, name: &str, raw: bool, lead: bool) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(super::SIGN);
        let mut d1 = vec![0u8; 112];
        d1[32..34].copy_from_slice(&8u16.to_le_bytes());
        d1[34..36].copy_from_slice(&1u16.to_le_bytes());
        d1[48] = 1;
        d1[49..62].copy_from_slice(b"0123456789012");
        d1[86..88].copy_from_slice(&56u16.to_le_bytes());
        b.extend(d1);
        b.extend(vec![0u8; 32 + 48]);
        let mut vol = b"ESSAI_TAMGA".to_vec();
        vol.resize(32, b' ');
        b.extend(vol);
        for v in [10u32, 4, 0, 0, 0] {
            b.extend(v.to_le_bytes());
        }
        b.extend(vec![0u8; 10 + 4 + 56]);
        // Deux morceaux dans le même fichier.
        let wide: Vec<u8> = format!("C:\\Images\\{name}").encode_utf16().flat_map(|c| c.to_le_bytes()).collect();
        b.extend(2u32.to_le_bytes());
        b.extend(6u32.to_le_bytes());
        b.extend(b"D\0:\0\\\0");
        let size = if raw { 2352u32 } else { 2048 };
        let first = if lead { -150 } else { 0 };
        let data_len = (data_sectors - first) as u32;
        let audio_at = data_len * size;
        for (kind, bytes, offset, start, sectors) in [
            (0x0000_0002u32, data_len * size, 0u32, first, data_len as i32),
            (0x0000_8001, (audio_sectors + 150) as u32 * 2352, audio_at, data_sectors, audio_sectors + 150),
        ] {
            b.extend(kind.to_le_bytes());
            b.extend(bytes.to_le_bytes());
            b.extend([0u8; 16]);
            b.extend(offset.to_le_bytes());
            b.extend([0u8; 12]);
            b.extend(start.to_le_bytes());
            b.extend(sectors.to_le_bytes());
            b.extend((wide.len() as u32).to_le_bytes());
            b.extend(&wide);
            b.extend([0u8; 4]);
        }
        // Session 1 : une entrée « A0 » (sans piste), puis les deux pistes.
        b.extend(1u16.to_le_bytes());
        b.push(3);
        b.push(3);
        b.extend((-150i32).to_le_bytes());
        b.extend((data_sectors + audio_sectors + 150).to_le_bytes());
        b.extend(1u16.to_le_bytes());
        b.extend(2u16.to_le_bytes());
        let entry = |kind: u8, ctl: u8, point: u8, pregap: u32, start: i32, len: i32| {
            let mut e = vec![0u8; 64];
            e[0] = kind;
            e[10] = ctl;
            e[12] = point;
            e[22..26].copy_from_slice(&pregap.to_le_bytes());
            e[42..46].copy_from_slice(&start.to_le_bytes());
            e[46..50].copy_from_slice(&len.to_le_bytes());
            if kind != 0 && kind != 6 {
                e.extend([0u8; 8]);
            }
            e
        };
        b.extend(entry(0, 0x14, 0xA0, 0, 0, 0));
        b.extend(entry(2, 0x14, 1, 150, -150, data_sectors + 150));
        b.extend(entry(1, 0x10, 2, 150, data_sectors, audio_sectors + 150));
        b.extend(0u32.to_le_bytes());
        b.extend(b"BWT5 STREAM FOOT");
        b
    }
}
