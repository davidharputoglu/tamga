//! Images compressées d'un seul tenant : .gz (gzip) et .xz. Elles se lisent dans l'ordre ; une lecture
//! en arrière recommence au début (la gravure et la conversion lisent dans l'ordre).

use super::{Packed, Source};
use anyhow::{anyhow, bail, Result};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Gz,
    Xz,
}

pub struct StreamSource {
    path: PathBuf,
    kind: Kind,
    len: u64,
    state: Mutex<Option<(Box<dyn Read + Send>, u64)>>,
}

impl StreamSource {
    fn decoder(&self) -> Result<Box<dyn Read + Send>> {
        let f = BufReader::with_capacity(1 << 20, File::open(&self.path).map_err(|_| anyhow!("err.discimg_missing: {}", self.path.display()))?);
        Ok(match self.kind {
            Kind::Gz => Box::new(flate2::read::MultiGzDecoder::new(f)),
            Kind::Xz => Box::new(liblzma::read::XzDecoder::new_multi_decoder(f)),
        })
    }
}

/// Nombre variable de l'index xz (7 bits par octet).
fn vli(b: &[u8], at: &mut usize) -> Option<u64> {
    let mut v = 0u64;
    for i in 0..9 {
        let c = *b.get(*at)?;
        *at += 1;
        v |= ((c & 0x7F) as u64) << (7 * i);
        if c & 0x80 == 0 {
            return Some(v);
        }
    }
    None
}

/// Taille décompressée d'un .xz, lue dans son index (fin du fichier) ; un seul flux.
fn xz_len(f: &mut File) -> Option<u64> {
    let total = f.metadata().ok()?.len();
    let mut foot = [0u8; 12];
    f.seek(SeekFrom::End(-12)).ok()?;
    f.read_exact(&mut foot).ok()?;
    if &foot[10..12] != b"YZ" {
        return None;
    }
    let index_size = (u32::from_le_bytes(foot[4..8].try_into().unwrap()) as u64 + 1) * 4;
    let mut idx = vec![0u8; index_size as usize];
    f.seek(SeekFrom::Start(total.checked_sub(12 + index_size)?)).ok()?;
    f.read_exact(&mut idx).ok()?;
    if idx[0] != 0 {
        return None;
    }
    let mut at = 1;
    let n = vli(&idx, &mut at)?;
    let mut sum = 0u64;
    for _ in 0..n {
        vli(&idx, &mut at)?;
        sum += vli(&idx, &mut at)?;
    }
    // Un seul flux : l'en-tête est au début du fichier.
    let mut head = [0u8; 6];
    f.seek(SeekFrom::Start(0)).ok()?;
    f.read_exact(&mut head).ok()?;
    (head == [0xFD, b'7', b'z', b'X', b'Z', 0]).then_some(sum)
}

/// Taille décompressée d'un .gz : les 4 derniers octets (à 4 Go près), corrigés par la taille du disque
/// écrite dans l'image ISO, sinon par la taille du fichier compressé.
fn gz_len(src: &StreamSource, compressed: u64) -> Result<u64> {
    let mut f = File::open(&src.path)?;
    let mut tail = [0u8; 4];
    f.seek(SeekFrom::End(-4))?;
    f.read_exact(&mut tail)?;
    let isize = u32::from_le_bytes(tail) as u64;
    let mut d = src.decoder()?;
    let mut head = vec![0u8; 17 * 2048];
    let n = d.read(&mut head).map(|first| {
        let mut got = first;
        while got < head.len() {
            match d.read(&mut head[got..]) {
                Ok(0) | Err(_) => break,
                Ok(k) => got += k,
            }
        }
        got
    })?;
    if n == head.len() && &head[16 * 2048 + 1..16 * 2048 + 6] == b"CD001" {
        let blocks = u32::from_le_bytes(head[16 * 2048 + 80..16 * 2048 + 84].try_into().unwrap()) as u64;
        let size = blocks * 2048;
        if size % (1 << 32) == isize {
            return Ok(size);
        }
    }
    let mut len = isize;
    while len < compressed.saturating_sub(1 << 20) {
        len += 1 << 32;
    }
    Ok(len)
}

pub fn open(path: &Path) -> Result<Packed> {
    let kind = match path.extension().map(|e| e.to_string_lossy().to_lowercase()).as_deref() {
        Some("gz") => Kind::Gz,
        Some("xz") => Kind::Xz,
        _ => bail!("err.discimg_unknown"),
    };
    let mut f = File::open(path).map_err(|_| anyhow!("err.discimg_missing: {}", path.display()))?;
    let compressed = f.metadata()?.len();
    let mut s = StreamSource { path: path.to_path_buf(), kind, len: 0, state: Mutex::new(None) };
    s.len = match kind {
        Kind::Xz => match xz_len(&mut f) {
            Some(l) => l,
            // Plusieurs flux : compté en décompressant une fois.
            None => std::io::copy(&mut s.decoder()?, &mut std::io::sink()).map_err(|_| anyhow!("err.discimg_damaged"))?,
        },
        Kind::Gz => gz_len(&s, compressed)?,
    };
    if s.len == 0 {
        bail!("err.discimg_damaged");
    }
    Ok(Packed::new(s))
}

impl Source for StreamSource {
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
        let mut g = self.state.lock().unwrap();
        if g.as_ref().is_none_or(|(_, p)| *p > pos) {
            *g = Some((self.decoder()?, 0));
        }
        let (d, p) = g.as_mut().unwrap();
        // Avancer jusqu'à la position voulue.
        let mut skip = pos - *p;
        let mut tmp = vec![0u8; 1 << 16];
        while skip > 0 {
            let k = d.read(&mut tmp[..skip.min(1 << 16) as usize]).map_err(|_| anyhow!("err.discimg_damaged"))?;
            if k == 0 {
                return Ok(0);
            }
            skip -= k as u64;
            *p += k as u64;
        }
        let want = buf.len().min((self.len - pos) as usize);
        let k = d.read(&mut buf[..want]).map_err(|_| anyhow!("err.discimg_damaged"))?;
        *p += k as u64;
        Ok(k)
    }
}
