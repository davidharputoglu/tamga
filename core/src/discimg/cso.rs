//! CSO / CISO (image ISO compressée par blocs, PSP et autres) : un en-tête « CISO », une table des
//! positions des blocs, puis les blocs compressés (deflate brut) ou tels quels.

use super::{Packed, Source};
use anyhow::{anyhow, bail, Result};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct CsoSource {
    path: PathBuf,
    len: u64,
    block: u64,
    /// Position de chaque bloc, et s'il est gardé tel quel (bit de poids fort).
    index: Vec<(u64, bool)>,
    cache: Mutex<(usize, Vec<u8>)>,
}

pub fn open(path: &Path) -> Result<Packed> {
    let mut f = File::open(path).map_err(|_| anyhow!("err.discimg_missing: {}", path.display()))?;
    let mut h = [0u8; 24];
    f.read_exact(&mut h).map_err(|_| anyhow!("err.discimg_unknown"))?;
    if &h[0..4] != b"CISO" {
        bail!("err.discimg_unknown");
    }
    let len = u64::from_le_bytes(h[8..16].try_into().unwrap());
    let block = u32::from_le_bytes(h[16..20].try_into().unwrap()) as u64;
    let align = h[21] as u32;
    if block == 0 || len == 0 || align > 20 {
        bail!("err.discimg_damaged");
    }
    let n = len.div_ceil(block) as usize + 1;
    let mut t = vec![0u8; n * 4];
    f.seek(SeekFrom::Start(24))?;
    f.read_exact(&mut t).map_err(|_| anyhow!("err.discimg_cut: {}", path.display()))?;
    let index = t
        .chunks_exact(4)
        .map(|c| {
            let v = u32::from_le_bytes(c.try_into().unwrap());
            (((v & 0x7FFF_FFFF) as u64) << align, v & 0x8000_0000 != 0)
        })
        .collect();
    Ok(Packed::new(CsoSource { path: path.to_path_buf(), len, block, index, cache: Mutex::new((usize::MAX, Vec::new())) }))
}

impl CsoSource {
    fn chunk(&self, i: usize) -> Result<Vec<u8>> {
        let (start, raw) = self.index[i];
        let end = self.index[i + 1].0;
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(start))?;
        let mut data = vec![0u8; end.saturating_sub(start).max(if raw { self.block } else { 0 }) as usize];
        let n = f.read(&mut data)?;
        data.truncate(n);
        let out_len = self.block.min(self.len - i as u64 * self.block) as usize;
        if raw {
            data.resize(out_len, 0);
            return Ok(data);
        }
        let mut out = vec![0u8; out_len];
        let mut d = flate2::read::DeflateDecoder::new(&data[..]);
        d.read_exact(&mut out).map_err(|_| anyhow!("err.discimg_damaged"))?;
        Ok(out)
    }
}

impl Source for CsoSource {
    fn len(&self) -> u64 {
        self.len
    }
    fn name(&self) -> String {
        self.path.display().to_string()
    }
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> Result<usize> {
        if pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        let i = (pos / self.block) as usize;
        let mut g = self.cache.lock().unwrap();
        if g.0 != i {
            g.1 = self.chunk(i)?;
            g.0 = i;
        }
        let at = (pos % self.block) as usize;
        let n = (g.1.len() - at).min(buf.len());
        buf[..n].copy_from_slice(&g.1[at..at + n]);
        Ok(n)
    }
}

#[cfg(test)]
pub mod tests {
    use std::io::Write;

    /// Fait une image CSO (pour les essais) : blocs compressés, un bloc sur trois tel quel.
    pub fn make(iso: &[u8], block: usize) -> Vec<u8> {
        let n = iso.len().div_ceil(block);
        let mut body = Vec::new();
        let mut index = Vec::new();
        let start = 24 + (n + 1) * 4;
        for (i, part) in iso.chunks(block).enumerate() {
            let pos = (start + body.len()) as u32;
            if i % 3 == 2 {
                index.push(pos | 0x8000_0000);
                body.extend(part);
            } else {
                index.push(pos);
                let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                e.write_all(part).unwrap();
                body.extend(e.finish().unwrap());
            }
        }
        index.push((start + body.len()) as u32);
        let mut out = b"CISO".to_vec();
        out.extend(24u32.to_le_bytes());
        out.extend((iso.len() as u64).to_le_bytes());
        out.extend((block as u32).to_le_bytes());
        out.extend([1u8, 0, 0, 0]);
        for v in index {
            out.extend(v.to_le_bytes());
        }
        out.extend(body);
        out
    }
}
