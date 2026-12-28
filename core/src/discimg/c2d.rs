//! C2D (WinOnCD, Roxio / Adaptec « VirtualCD ») : en-tête, puis une entrée par piste et par index.

use super::{Mode, Seg, Track};
use anyhow::{anyhow, bail, Result};
use std::path::Path;

fn le16(b: &[u8], at: usize) -> u64 {
    u16::from_le_bytes([b[at], b[at + 1]]) as u64
}
fn le32(b: &[u8], at: usize) -> u64 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as u64
}

pub fn parse(path: &Path) -> Result<super::Layout> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let mut h = vec![0u8; 196];
    f.read_exact(&mut h).map_err(|_| anyhow!("err.discimg_unknown"))?;
    if !(h.starts_with(b"Roxio Image File Format") || h.starts_with(b"Adaptec CeQuadrat VirtualCD File")) {
        bail!("err.discimg_unknown");
    }
    let has_upc = le16(&h, 34) != 0;
    let upc: String = h[36..49].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
    let num = le16(&h, 50) as usize;
    let tracks_at = le32(&h, 56) as usize;
    // Les entrées sont lues avec le reste du fichier de description (avant les données).
    let mut d = vec![0u8; tracks_at + num * 44];
    use std::io::{Seek, SeekFrom};
    f.seek(SeekFrom::Start(0))?;
    f.read_exact(&mut d).map_err(|_| anyhow!("err.discimg_damaged"))?;
    struct E {
        first: u64,
        last: u64,
        offset: u64,
        size: u64,
        isrc: String,
        flags: u8,
        session: u32,
        point: u32,
        index: u8,
        mode: u8,
        compressed: bool,
    }
    let entries: Vec<E> = (0..num)
        .map(|i| {
            let e = &d[tracks_at + i * 44..tracks_at + i * 44 + 44];
            E {
                first: le32(e, 4),
                last: le32(e, 8),
                offset: u64::from_le_bytes(e[12..20].try_into().unwrap()),
                size: le32(e, 20),
                isrc: e[24..36].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect(),
                flags: e[36],
                session: e[37] as u32,
                point: e[38] as u32,
                index: e[39],
                mode: e[40],
                compressed: e[41] != 0,
            }
        })
        .collect();
    let mut tracks: Vec<Track> = Vec::new();
    let mut i = 0;
    while i < entries.len() {
        // Entrées d'une même piste : index 0 (prégap), 1, 2…
        let e = &entries[i];
        let mut j = i;
        while j < entries.len() && entries[j].point == e.point && entries[j].session == e.session {
            j += 1;
        }
        let group = &entries[i..j];
        if group.iter().any(|g| g.compressed) {
            bail!("err.discimg_unsupported: C2D compressé");
        }
        let (mode, sub) = match (e.mode, e.size) {
            (0 | 0xFF, 2352) => (Mode::Audio, 0),
            (0 | 0xFF, 2448) => (Mode::Audio, 96),
            (1, 2048) => (Mode::Mode1, 0),
            (1, 2352) => (Mode::Mode1Raw, 0),
            (1, 2448) => (Mode::Mode1Raw, 96),
            (2, 2048) => (Mode::Mode2Form1, 0),
            (2, 2324) => (Mode::Mode2Form2, 0),
            (2, 2336) => (Mode::Mode2, 0),
            (2, 2352) => (Mode::Mode2Raw, 0),
            (2, 2448) => (Mode::Mode2Raw, 96),
            (m, s) => bail!("err.discimg_unsupported: C2D {m}/{s}"),
        };
        let first = group[0].first;
        let last = group.iter().map(|g| g.last).max().unwrap_or(first);
        let block = mode.size() + sub;
        let mut t = Track::new(e.point, e.session.max(1), mode, sub);
        t.segs.push(Seg::File { path: path.to_path_buf(), offset: e.offset, bytes: (last + 1 - first) * block, big_endian: false });
        // Index 0 : le prégap est dans le fichier.
        let one = group.iter().find(|g| g.index == 1).map(|g| g.first).unwrap_or(first);
        t.pregap = one - first;
        t.indexes = group.iter().filter(|g| g.index > 1).map(|g| g.first - one).collect();
        if group.iter().find(|g| g.index == 1).map(|g| g.isrc.len()) == Some(12) {
            t.isrc = group.iter().find(|g| g.index == 1).map(|g| g.isrc.clone());
        }
        t.copy = e.flags & 1 != 0;
        t.preemph = e.flags & 2 != 0;
        tracks.push(t);
        i = j;
    }
    let catalog = (has_upc && upc.len() == 13).then_some(upc);
    Ok(super::Layout { format: "c2d", tracks, catalog })
}

#[cfg(test)]
pub mod tests {
    /// Un .c2d d'essai : en-tête, puis les entrées (mode, taille, premier, dernier, position, index, piste).
    pub fn make(data: &[u8], entries: &[(u8, u32, u32, u32, u64, u8, u8)]) -> Vec<u8> {
        let mut h = vec![0u8; 196];
        h[..27].copy_from_slice(b"Roxio Image File Format 3.0");
        h[32..34].copy_from_slice(&196u16.to_le_bytes());
        h[50..52].copy_from_slice(&(entries.len() as u16).to_le_bytes());
        h[56..60].copy_from_slice(&196u32.to_le_bytes());
        let data_at = 196 + entries.len() * 44;
        for &(mode, size, first, last, offset, index, point) in entries {
            let mut e = vec![0u8; 44];
            e[0..4].copy_from_slice(&44u32.to_le_bytes());
            e[4..8].copy_from_slice(&first.to_le_bytes());
            e[8..12].copy_from_slice(&last.to_le_bytes());
            e[12..20].copy_from_slice(&(data_at as u64 + offset).to_le_bytes());
            e[20..24].copy_from_slice(&size.to_le_bytes());
            e[36] = if mode == 0 { 0 } else { 4 };
            e[37] = 1;
            e[38] = point;
            e[39] = index;
            e[40] = mode;
            h.extend(e);
        }
        h.extend(data);
        h
    }
}
