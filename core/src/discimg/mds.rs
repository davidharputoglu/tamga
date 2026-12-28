//! MDS/MDF (Alcohol 120 %, DAEMON Tools). Le .mds décrit le disque (sessions, pistes, prégaps), le .mdf
//! (parfois découpé en .md0, .md1…) contient les secteurs.

use super::{find_file, Data, Mode, Packed, Seg, Source, Track};
use anyhow::{anyhow, bail, Result};
use std::path::{Path, PathBuf};

fn le16(b: &[u8], at: usize) -> Result<u64> {
    b.get(at..at + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u64).ok_or_else(|| anyhow!("err.discimg_damaged"))
}
fn le32(b: &[u8], at: usize) -> Result<u64> {
    b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as u64).ok_or_else(|| anyhow!("err.discimg_damaged"))
}
fn le64(b: &[u8], at: usize) -> Result<u64> {
    b.get(at..at + 8).map(|x| u64::from_le_bytes(x.try_into().unwrap())).ok_or_else(|| anyhow!("err.discimg_damaged"))
}

/// Version du .mds : 1 (Alcohol 120 %), 2 (Alcohol 2.0, DAEMON Tools : lu par mdx.rs).
pub fn version(mds: &[u8]) -> Option<u8> {
    (mds.len() >= 17 && &mds[0..16] == b"MEDIA DESCRIPTOR").then(|| mds[16])
}

/// Plusieurs fichiers de données à la suite (images de DVD découpées).
struct Parts {
    name: String,
    files: Vec<(PathBuf, u64)>,
}

impl Source for Parts {
    fn len(&self) -> u64 {
        self.files.iter().map(|f| f.1).sum()
    }
    fn name(&self) -> String {
        self.name.clone()
    }
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> Result<usize> {
        use std::io::{Read, Seek, SeekFrom};
        let mut start = 0u64;
        for (p, l) in &self.files {
            if pos < start + l {
                let mut f = std::fs::File::open(p).map_err(|_| anyhow!("err.discimg_missing: {}", p.display()))?;
                f.seek(SeekFrom::Start(pos - start))?;
                let n = ((start + l - pos) as usize).min(buf.len());
                return Ok(f.read(&mut buf[..n])?);
            }
            start += l;
        }
        Ok(0)
    }
}

/// Fichier de données nommé dans le .mds (« *.mdf » : le nom du .mds avec une autre extension).
pub(super) fn data_name(mds_path: &Path, declared: &str) -> PathBuf {
    let dir = mds_path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = match declared.strip_prefix("*.") {
        Some(ext) => format!("{}.{ext}", mds_path.file_stem().unwrap_or_default().to_string_lossy()),
        None => declared.to_string(),
    };
    find_file(dir, &name, Some(&mds_path.with_extension("mdf")))
}

/// Nom écrit à `at` dans le .mds : UTF-16 (Windows) ou octets simples, fini par un zéro.
pub(super) fn read_name(mds: &[u8], at: usize, wide: bool) -> String {
    if wide {
        let u: Vec<u16> = mds.get(at..).unwrap_or(&[]).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
        String::from_utf16_lossy(&u)
    } else {
        mds.get(at..).unwrap_or(&[]).iter().take_while(|&&c| c != 0).map(|&c| c as char).collect()
    }
}

pub fn parse(path: &Path) -> Result<super::Layout> {
    let mds = std::fs::read(path)?;
    match version(&mds) {
        Some(1) => {}
        Some(2) => return super::mdx::parse(path, None),
        _ => bail!("err.discimg_unknown"),
    }
    let medium = le16(&mds, 18)?;
    let dvd = medium >= 0x10;
    let num_sessions = le16(&mds, 20)?;
    let sessions_at = le32(&mds, 80)? as usize;
    let mut tracks = Vec::new();
    for s in 0..num_sessions as usize {
        let sb = sessions_at + s * 24;
        let session = le16(&mds, sb + 8)? as u32;
        let num_blocks = *mds.get(sb + 10).ok_or_else(|| anyhow!("err.discimg_damaged"))? as usize;
        let blocks_at = le32(&mds, sb + 20)? as usize;
        for i in 0..num_blocks {
            let b = blocks_at + i * 80;
            let tb = mds.get(b..b + 80).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
            let point = tb[4];
            if !(1..=99).contains(&point) {
                continue;
            }
            let (mode_code, sub_code, ctl) = (tb[0] & 0x0F, tb[1], tb[2] & 0x0F);
            let extra_at = le32(tb, 12)? as usize;
            let sector = le16(tb, 16)?;
            let start_offset = le64(tb, 40)?;
            let num_files = le32(tb, 48)? as usize;
            let footer_at = le32(tb, 52)? as usize;
            let sub = if sub_code == 0x08 { 96 } else { 0 };
            let main = sector.checked_sub(sub).filter(|m| *m > 0).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
            // Genre : seul le chiffre de droite compte (avec ou sans 8).
            let mode = match (mode_code & 7, main) {
                (1, 2352) => Mode::Audio,
                (2, 2048) => Mode::Mode1,
                (2, 2352) => Mode::Mode1Raw,
                (4, 2048) => Mode::Mode2Form1,
                (5, 2324) | (5, 2328) => Mode::Mode2Form2,
                (0 | 3 | 4 | 5 | 7, 2352) => Mode::Mode2Raw,
                (0 | 3 | 7, 2336) => Mode::Mode2,
                _ => bail!("err.discimg_unsupported: MDS {mode_code:#x}/{main}"),
            };
            // Mode 2 forme 2 en 2328 octets : 4 octets de code en plus, sautés comme un sous-canal.
            let sub = sub + main - mode.size();
            let (pregap, length) = if !dvd && extra_at != 0 { (le32(&mds, extra_at)?, le32(&mds, extra_at + 4)?) } else { (0, 0) };
            // Fichiers de la piste (un seul, sauf DVD découpés).
            let mut files = Vec::new();
            for j in 0..num_files.max(1) {
                let fa = footer_at + j * 16;
                let name_at = le32(&mds, fa)? as usize;
                let wide = le32(&mds, fa + 4)? != 0;
                let p = data_name(path, &read_name(&mds, name_at, wide));
                let l = std::fs::metadata(&p).map_err(|_| anyhow!("err.discimg_missing: {}", p.display()))?.len();
                files.push((p, l));
            }
            let data = if files.len() == 1 {
                Data::File(files[0].0.clone())
            } else {
                Data::Packed(Packed::new(Parts { name: path.display().to_string(), files: files.clone() }))
            };
            let block = mode.size() + sub;
            let total = files.iter().map(|f| f.1).sum::<u64>();
            let bytes = if length > 0 { length * block } else { total.saturating_sub(start_offset) };
            let mut t = Track::new(point as u32, session.max(1), mode, sub);
            t.segs.push(match &data {
                Data::File(p) => Seg::File { path: p.clone(), offset: start_offset, bytes, big_endian: false },
                Data::Packed(s) => Seg::Packed { src: s.clone(), offset: start_offset, bytes, big_endian: false },
            });
            // Le prégap n'est pas dans le .mdf ; celui de la première piste (2 s) est toujours là.
            t.zero_pregap = if tracks.is_empty() { pregap.saturating_sub(150) } else { pregap };
            t.preemph = ctl & 1 != 0;
            t.copy = ctl & 2 != 0;
            t.four_ch = ctl & 8 != 0;
            tracks.push(t);
        }
    }
    Ok(super::Layout { format: "mds", tracks, catalog: None })
}

#[cfg(test)]
pub mod tests {
    /// Un .mds d'essai : une piste de données (mode 1, 2048) et une de musique, prégap de 2 s avant la musique.
    pub fn make(data_sectors: u32, audio_sectors: u32, mdf_name: &str) -> Vec<u8> {
        let mut m = vec![0u8; 88];
        m[0..16].copy_from_slice(b"MEDIA DESCRIPTOR");
        m[16] = 1;
        m[17] = 5;
        m[20..22].copy_from_slice(&1u16.to_le_bytes());
        let sessions_at = 88u32;
        m[80..84].copy_from_slice(&sessions_at.to_le_bytes());
        let blocks_at = sessions_at + 24;
        let mut s = vec![0u8; 24];
        s[8..10].copy_from_slice(&1u16.to_le_bytes());
        s[10] = 5;
        s[12..14].copy_from_slice(&1u16.to_le_bytes());
        s[14..16].copy_from_slice(&2u16.to_le_bytes());
        s[20..24].copy_from_slice(&blocks_at.to_le_bytes());
        m.extend(s);
        let extra_at = blocks_at + 5 * 80;
        let footer_at = extra_at + 16;
        let name_at = footer_at + 16;
        let block = |mode: u8, point: u8, ctl: u8, extra: u32, size: u16, start: u32, offset: u64, files: u32| {
            let mut b = vec![0u8; 80];
            b[0] = mode;
            b[2] = ctl;
            b[4] = point;
            b[12..16].copy_from_slice(&extra.to_le_bytes());
            b[16..18].copy_from_slice(&size.to_le_bytes());
            b[36..40].copy_from_slice(&start.to_le_bytes());
            b[40..48].copy_from_slice(&offset.to_le_bytes());
            b[48..52].copy_from_slice(&files.to_le_bytes());
            b[52..56].copy_from_slice(&if files > 0 { footer_at } else { 0 }.to_le_bytes());
            b
        };
        m.extend(block(0, 0xA0, 0x14, 0, 0, 0, 0, 0));
        m.extend(block(0, 0xA1, 0x10, 0, 0, 0, 0, 0));
        m.extend(block(0, 0xA2, 0x10, 0, 0, 0, 0, 0));
        m.extend(block(0xAA, 1, 0x14, extra_at, 2048, 0, 0, 1));
        let audio_at = data_sectors as u64 * 2048;
        m.extend(block(0xA9, 2, 0x10, extra_at + 8, 2352, data_sectors + 150, audio_at, 1));
        for (pre, len) in [(150u32, data_sectors), (150, audio_sectors)] {
            m.extend(pre.to_le_bytes());
            m.extend(len.to_le_bytes());
        }
        let mut footer = vec![0u8; 16];
        footer[0..4].copy_from_slice(&name_at.to_le_bytes());
        m.extend(footer);
        m.extend(mdf_name.as_bytes());
        m.push(0);
        m
    }
}
