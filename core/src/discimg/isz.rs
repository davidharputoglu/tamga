//! ISZ (UltraISO) : une image ISO compressée par morceaux (zlib ou bzip2), parfois chiffrée (AES, avec
//! le mot de passe choisi à sa création), parfois découpée en plusieurs fichiers (.isz, .i01, .i02…).
//! Le format a été publié par son éditeur (EZB Systems).

use super::{Packed, Source};
use anyhow::{anyhow, bail, Result};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const SIG: &[u8; 4] = b"IsZ!";

/// Les tables de l'ISZ sont brouillées par un XOR avec la signature inversée.
fn unscramble(data: &mut [u8]) {
    for (i, b) in data.iter_mut().enumerate() {
        *b ^= !SIG[i % 4];
    }
}

fn le16(b: &[u8], at: usize) -> u64 {
    u16::from_le_bytes([b[at], b[at + 1]]) as u64
}
fn le32(b: &[u8], at: usize) -> u64 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as u64
}
fn le64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// Un morceau compressé.
#[derive(Clone, Copy, Debug)]
struct Chunk {
    /// 0 : des zéros ; 1 : tel quel ; 2 : zlib ; 3 : bzip2.
    kind: u8,
    len: u64,
    /// Fichier (segment) et position où il commence.
    seg: usize,
    pos: u64,
}

/// Chiffrement AES (mot de passe utilisé tel quel comme clé, ECB).
enum Cipher {
    None,
    A128(aes::Aes128),
    A192(aes::Aes192),
    A256(aes::Aes256),
}

impl Cipher {
    fn decrypt(&self, data: &mut [u8]) {
        use aes::cipher::{generic_array::GenericArray, BlockDecrypt};
        let n = data.len() & !15;
        for block in data[..n].chunks_exact_mut(16) {
            let b = GenericArray::from_mut_slice(block);
            match self {
                Cipher::None => return,
                Cipher::A128(c) => c.decrypt_block(b),
                Cipher::A192(c) => c.decrypt_block(b),
                Cipher::A256(c) => c.decrypt_block(b),
            }
        }
    }
}

pub struct IszSource {
    name: String,
    files: Vec<PathBuf>,
    chunks: Vec<Chunk>,
    block: u64,
    len: u64,
    cipher: Cipher,
    cache: Mutex<(usize, Vec<u8>)>,
}

/// L'image ISZ est-elle protégée par un mot de passe ?
pub fn needs_password(path: &Path) -> Result<bool> {
    let mut h = [0u8; 64];
    let mut f = File::open(path)?;
    let n = f.read(&mut h)?;
    if n < 48 || &h[0..4] != SIG {
        bail!("err.discimg_unknown");
    }
    Ok(h[16] != 0)
}

/// Ouvre une image ISZ (`password` : celui choisi à sa création, si elle est protégée).
pub fn open(path: &Path, password: Option<&str>) -> Result<Packed> {
    let mut f = File::open(path).map_err(|_| anyhow!("err.discimg_missing: {}", path.display()))?;
    let mut h = [0u8; 64];
    let n = f.read(&mut h)?;
    if n < 48 || &h[0..4] != SIG {
        bail!("err.discimg_unknown");
    }
    let sect_size = le16(&h, 10);
    let total_sectors = le32(&h, 12);
    let encryption = h[16];
    let segment_size = le64(&h, 17);
    let num_blocks = le32(&h, 25);
    let block = le32(&h, 29);
    let ptr_len = h[33] as usize;
    let chunk_offs = le32(&h, 35);
    let seg_offs = le32(&h, 39);
    let data_offs = le32(&h, 43);
    let len = total_sectors * sect_size;
    if block == 0 || num_blocks == 0 || ptr_len > 4 || len == 0 {
        bail!("err.discimg_damaged");
    }
    let cipher = match encryption {
        0 => Cipher::None,
        2..=4 => {
            let Some(pw) = password.filter(|p| !p.is_empty()) else { bail!("err.discimg_password") };
            use aes::cipher::KeyInit;
            let size = [16, 24, 32][(encryption - 2) as usize];
            let mut key = vec![0u8; size];
            let b = pw.as_bytes();
            key[..b.len().min(size)].copy_from_slice(&b[..b.len().min(size)]);
            match size {
                16 => Cipher::A128(aes::Aes128::new_from_slice(&key).unwrap()),
                24 => Cipher::A192(aes::Aes192::new_from_slice(&key).unwrap()),
                _ => Cipher::A256(aes::Aes256::new_from_slice(&key).unwrap()),
            }
        }
        _ => bail!("err.discimg_unsupported: ISZ {encryption}"),
    };
    // Morceaux : (genre, longueur) dans la table, brouillée.
    let mut kinds: Vec<(u8, u64)> = Vec::new();
    if chunk_offs != 0 {
        let mut t = vec![0u8; num_blocks as usize * ptr_len];
        f.seek(SeekFrom::Start(chunk_offs))?;
        f.read_exact(&mut t).map_err(|_| anyhow!("err.discimg_damaged"))?;
        unscramble(&mut t);
        let bits = ptr_len * 8 - 2;
        for p in t.chunks_exact(ptr_len) {
            let mut v = 0u64;
            for (i, b) in p.iter().enumerate() {
                v |= (*b as u64) << (8 * i);
            }
            kinds.push((((v >> bits) & 3) as u8, v & ((1u64 << bits) - 1)));
        }
    } else {
        for i in 0..num_blocks {
            let l = if i == num_blocks - 1 && len % block != 0 { len % block } else { block };
            kinds.push((1, l));
        }
    }
    // Fichiers : un seul, ou plusieurs (.isz, .i01, .i02… ; ou nom.part01.isz…).
    let mut segs: Vec<(u64, u64, u64)> = Vec::new(); // (premier morceau, nombre, début des données)
    let mut files = vec![path.to_path_buf()];
    if seg_offs != 0 {
        f.seek(SeekFrom::Start(seg_offs))?;
        loop {
            let mut s = [0u8; 24];
            f.read_exact(&mut s).map_err(|_| anyhow!("err.discimg_damaged"))?;
            unscramble(&mut s);
            if le64(&s, 0) == 0 {
                break;
            }
            segs.push((le32(&s, 12), le32(&s, 8), le32(&s, 16)));
            if segs.len() > 99 {
                bail!("err.discimg_damaged");
            }
        }
        for i in 1..segs.len() {
            files.push(part_name(path, i).ok_or_else(|| anyhow!("err.discimg_missing: {}", path.display()))?);
        }
    }
    if segs.is_empty() {
        segs.push((0, num_blocks, data_offs));
    }
    let _ = segment_size;
    // Position de chaque morceau : à la suite dans son fichier ; un morceau peut finir dans le suivant.
    let mut chunks = Vec::with_capacity(kinds.len());
    for (s, &(first, count, start)) in segs.iter().enumerate() {
        let mut pos = start;
        for k in first..(first + count).min(kinds.len() as u64) {
            let (kind, l) = kinds[k as usize];
            chunks.push(Chunk { kind, len: l, seg: s, pos });
            pos += l;
        }
    }
    if chunks.len() != kinds.len() {
        bail!("err.discimg_damaged");
    }
    let src = IszSource { name: path.display().to_string(), files, chunks, block, len, cipher, cache: Mutex::new((usize::MAX, Vec::new())) };
    // Mauvais mot de passe : le premier morceau ne se décompresse pas.
    if !matches!(src.cipher, Cipher::None) {
        src.chunk(0).map_err(|_| anyhow!("err.discimg_bad_password"))?;
    }
    Ok(Packed::new(src))
}

/// Nom du fichier n° `i` d'une image découpée.
fn part_name(first: &Path, i: usize) -> Option<PathBuf> {
    let name = first.file_name()?.to_string_lossy().into_owned();
    let low = name.to_lowercase();
    let dir = first.parent().unwrap_or(Path::new("."));
    let cand = if let Some(p) = low.find(".part001.isz") {
        format!("{}.part{:03}.isz", &name[..p], i + 1)
    } else if let Some(p) = low.find(".part01.isz") {
        format!("{}.part{:02}.isz", &name[..p], i + 1)
    } else {
        format!("{}.i{:02}", &name[..name.len() - 4], i)
    };
    let p = dir.join(&cand);
    if p.is_file() {
        return Some(p);
    }
    // Majuscules ou minuscules différentes.
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|e| e.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&cand)))
}

impl IszSource {
    /// Lit et décode le morceau `i` (taille `block`, sauf le dernier).
    fn chunk(&self, i: usize) -> Result<Vec<u8>> {
        let c = self.chunks[i];
        let out_len = if i == self.chunks.len() - 1 && self.len % self.block != 0 { self.len % self.block } else { self.block } as usize;
        if c.kind == 0 {
            return Ok(vec![0u8; out_len]);
        }
        // Données brutes, éventuellement à cheval sur deux fichiers.
        let mut raw = vec![0u8; c.len as usize];
        let mut f = File::open(&self.files[c.seg]).map_err(|_| anyhow!("err.discimg_missing: {}", self.files[c.seg].display()))?;
        f.seek(SeekFrom::Start(c.pos))?;
        let mut got = 0;
        while got < raw.len() {
            let n = f.read(&mut raw[got..])?;
            if n == 0 {
                break;
            }
            got += n;
        }
        if got < raw.len() {
            let next = self.files.get(c.seg + 1).ok_or_else(|| anyhow!("err.discimg_cut: {}", self.name))?;
            let mut g = File::open(next).map_err(|_| anyhow!("err.discimg_missing: {}", next.display()))?;
            // Le reste est juste avant les données du fichier suivant.
            let start = self.chunks.iter().find(|x| x.seg == c.seg + 1).map(|x| x.pos).unwrap_or(0);
            let rest = (raw.len() - got) as u64;
            g.seek(SeekFrom::Start(start.saturating_sub(rest)))?;
            g.read_exact(&mut raw[got..]).map_err(|_| anyhow!("err.discimg_cut: {}", self.name))?;
        }
        self.cipher.decrypt(&mut raw);
        let mut out = vec![0u8; out_len];
        match c.kind {
            1 => {
                let n = raw.len().min(out_len);
                out[..n].copy_from_slice(&raw[..n]);
            }
            2 => {
                let mut d = flate2::read::ZlibDecoder::new(&raw[..]);
                d.read_exact(&mut out).map_err(|_| anyhow!("err.discimg_damaged"))?;
            }
            _ => {
                // L'en-tête bzip2 est effacé dans le fichier : « BZh » est remis.
                if raw.len() >= 3 {
                    raw[..3].copy_from_slice(b"BZh");
                }
                let mut d = bzip2::read::BzDecoder::new(&raw[..]);
                d.read_exact(&mut out).map_err(|_| anyhow!("err.discimg_damaged"))?;
            }
        }
        Ok(out)
    }
}

impl Source for IszSource {
    fn len(&self) -> u64 {
        self.len
    }

    fn name(&self) -> String {
        self.name.clone()
    }

    fn read_at(&self, pos: u64, buf: &mut [u8]) -> Result<usize> {
        if pos >= self.len || buf.is_empty() {
            return Ok(0);
        }
        let i = (pos / self.block) as usize;
        let mut guard = self.cache.lock().unwrap();
        if guard.0 != i {
            guard.1 = self.chunk(i)?;
            guard.0 = i;
        }
        let at = (pos % self.block) as usize;
        let n = (guard.1.len() - at).min(buf.len());
        buf[..n].copy_from_slice(&guard.1[at..at + n]);
        Ok(n)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    /// Fait une image ISZ (pour les essais) : morceaux zlib, zéros, bzip2, tels quels ; chiffrée en AES-128
    /// si `password`.
    pub fn make(iso: &[u8], block: usize, password: Option<&str>) -> Vec<u8> {
        use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
        let enc = password.map(|p| {
            let mut key = [0u8; 16];
            key[..p.len().min(16)].copy_from_slice(&p.as_bytes()[..p.len().min(16)]);
            aes::Aes128::new_from_slice(&key).unwrap()
        });
        let mut chunks: Vec<(u8, Vec<u8>)> = Vec::new();
        for (i, part) in iso.chunks(block).enumerate() {
            let (kind, mut data) = if part.iter().all(|&b| b == 0) {
                (0u8, Vec::new())
            } else if i % 3 == 1 {
                let mut e = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::default());
                e.write_all(part).unwrap();
                let mut v = e.finish().unwrap();
                v[..3].copy_from_slice(b"\0\0\0");
                (3, v)
            } else if i % 3 == 2 {
                (1, part.to_vec())
            } else {
                let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
                e.write_all(part).unwrap();
                (2, e.finish().unwrap())
            };
            if let Some(c) = &enc {
                let n = data.len() & !15;
                for b in data[..n].chunks_exact_mut(16) {
                    c.encrypt_block(GenericArray::from_mut_slice(b));
                }
            }
            chunks.push((kind, data));
        }
        let ptr_len = 3usize;
        let mut table = Vec::new();
        for (k, d) in &chunks {
            let v = ((*k as u32) << 22) | d.len() as u32;
            table.extend(&v.to_le_bytes()[..3]);
        }
        unscramble(&mut table);
        let header_len = 64usize;
        let data_offs = header_len + table.len();
        let mut h = vec![0u8; header_len];
        h[0..4].copy_from_slice(SIG);
        h[4] = 64;
        h[5] = 1;
        h[10..12].copy_from_slice(&2048u16.to_le_bytes());
        h[12..16].copy_from_slice(&((iso.len() / 2048) as u32).to_le_bytes());
        h[16] = if password.is_some() { 2 } else { 0 };
        h[25..29].copy_from_slice(&(chunks.len() as u32).to_le_bytes());
        h[29..33].copy_from_slice(&(block as u32).to_le_bytes());
        h[33] = ptr_len as u8;
        h[35..39].copy_from_slice(&(header_len as u32).to_le_bytes());
        h[43..47].copy_from_slice(&(data_offs as u32).to_le_bytes());
        let mut out = h;
        out.extend(table);
        for (_, d) in chunks {
            out.extend(d);
        }
        out
    }
}
