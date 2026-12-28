//! DAA (PowerISO) et GBI (gBurner) : une image ISO compressée par morceaux (zlib, ou LZMA avec le filtre
//! x86), parfois découpée en plusieurs fichiers, parfois protégée par un mot de passe. Le format a été
//! décrit par les programmes libres daa2iso (Luigi Auriemma) et CDEmu.

use super::{Packed, Source};
use anyhow::{anyhow, bail, Result};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

fn le32(b: &[u8], at: usize) -> u64 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as u64
}
fn le64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// CRC32 (celui de zlib).
fn crc32(data: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(data);
    c.sum()
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Comp {
    None,
    Zlib,
    Lzma,
}

#[derive(Clone, Copy, Debug)]
struct Chunk {
    offset: u64,
    len: u64,
    comp: Comp,
}

/// Les fichiers d'une image découpée, à la suite : (fichier, début des données, début, fin).
struct Part {
    path: PathBuf,
    data_at: u64,
    start: u64,
    end: u64,
}

/// Tables de déchiffrement d'une image protégée (une par taille de bloc, de 1 à 128 octets).
struct Crypt {
    tables: Vec<[u8; 256]>,
}

impl Crypt {
    fn new(password: &[u8]) -> Self {
        let tables = (1..=128).map(|n| table(password, n)).collect();
        Crypt { tables }
    }

    /// Déchiffre un bloc de `data.len()` octets (128 au plus).
    fn block(&self, data: &[u8]) -> Vec<u8> {
        let size = data.len();
        let tab = &self.tables[size - 1];
        let mut out = vec![0u8; size];
        for (i, &b) in data.iter().enumerate() {
            let mut c = b & 15;
            let t = tab[i << 1];
            if t & 1 != 0 {
                c <<= 4;
            }
            out[(t >> 1) as usize] |= c;
            let mut c = b >> 4;
            let t = tab[(i << 1) + 1];
            if t & 1 != 0 {
                c <<= 4;
            }
            out[(t >> 1) as usize] |= c;
        }
        out
    }

    fn buffer(&self, data: &mut [u8]) {
        for part in data.chunks_mut(128) {
            let d = self.block(part);
            part.copy_from_slice(&d);
        }
    }
}

/// Table de déchiffrement pour un bloc de `num` octets (algorithme de daa2iso).
fn table(pass: &[u8], num: usize) -> [u8; 256] {
    let p0 = *pass.first().unwrap_or(&0) as i32;
    // (Mots de passe en lettres simples : les octets sont lus sans signe.)
    let d = (num << 1) as i32;
    let mut tmp = [0i16; 256];
    for (i, t) in tmp.iter_mut().enumerate() {
        *t = i as i16;
    }
    let mut tab = [0u8; 256];
    if d <= 64 {
        let mut a = p0 >> 5;
        if a >= d {
            a = d - 1;
        }
        for c in 0..d {
            let mut s = 0;
            while s != 11 {
                a += 1;
                if a == d {
                    a = 0;
                }
                if tmp[a as usize] != -1 {
                    s += 1;
                }
            }
            tab[c as usize] = a as u8;
            tmp[a as usize] = -1;
        }
        return tab;
    }
    let mut a = p0 >> 5;
    let b = d - 32;
    tmp[(a + 32) as usize] = -1;
    tab[0] = (a + 32) as u8;
    let mut p = 1usize;
    let mut s = 1;
    while s < b {
        let mut c = 11i32;
        if p < pass.len() {
            c = pass[p] as i32;
            p += 1;
            if c == 0 {
                c = 11;
            }
        }
        let mut i = 0;
        while i != c {
            a += 1;
            if a == d {
                a = 32;
            }
            if tmp[a as usize] != -1 {
                i += 1;
            }
        }
        tmp[a as usize] = -1;
        tab[s as usize] = a as u8;
        s += 1;
    }
    let mut i = p0 & 7;
    if i == 0 {
        i = 7;
    }
    while s < d {
        let mut c = 0;
        while c != i {
            a += 1;
            if a == d {
                a = 0;
            }
            if tmp[a as usize] != -1 {
                c += 1;
            }
        }
        tmp[a as usize] = -1;
        tab[s as usize] = a as u8;
        s += 1;
    }
    for k in 0..d as usize {
        tmp[k] = tab[k] as i16;
    }
    let i = p0 & 24;
    if i != 0 {
        let mut a = 0i32;
        for s in 0..d as usize {
            let mut c = 0;
            while c != i {
                a += 1;
                if a == d {
                    a = 0;
                }
                if tmp[a as usize] != -1 {
                    c += 1;
                }
            }
            let v = tmp[a as usize];
            tmp[a as usize] = -1;
            tab[s] = v as u8;
        }
    }
    tab
}

pub struct DaaSource {
    name: String,
    parts: Vec<Part>,
    chunks: Vec<Chunk>,
    chunk_size: u64,
    len: u64,
    lzma_props: [u8; 5],
    x86: bool,
    crypt: Option<Crypt>,
    cache: Mutex<(usize, Vec<u8>)>,
}

/// Nom du fichier n° `i` (à partir de 0) d'une image découpée.
fn part_name(first: &Path, i: usize) -> PathBuf {
    let name = first.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let low = name.to_lowercase();
    let dir = first.parent().unwrap_or(Path::new("."));
    let cand = if let Some(p) = low.rfind("001.") {
        format!("{}{:03}{}", &name[..p], i + 1, &name[p + 3..])
    } else if let Some(p) = low.rfind("01.") {
        format!("{}{:02}{}", &name[..p], i + 1, &name[p + 2..])
    } else {
        // nom.daa, nom.d00, nom.d01…
        format!("{}{:02}", &name[..name.len().saturating_sub(2)], i - 1)
    };
    let p = dir.join(&cand);
    if p.is_file() {
        return p;
    }
    std::fs::read_dir(dir).ok().and_then(|rd| rd.flatten().map(|e| e.path()).find(|e| e.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(&cand)))).unwrap_or(p)
}

/// Lit `n` bits à la position `bit` (de poids faible d'abord).
fn read_bits(data: &[u8], bit: usize, n: u32, obfuscated: bool) -> u64 {
    let mut v = 0u64;
    for k in 0..n as usize {
        let b = bit + k;
        if data.get(b >> 3).is_some_and(|byte| byte >> (b & 7) & 1 != 0) {
            v |= 1 << k;
        }
    }
    if obfuscated {
        // Masque toujours le même (le compteur n'avance pas dans les programmes qui lisent ce format).
        v ^= 0x0A0A_0A0A;
    }
    if n < 64 {
        v & ((1u64 << n) - 1)
    } else {
        v
    }
}

/// L'image DAA est-elle protégée par un mot de passe ?
pub fn needs_password(path: &Path) -> bool {
    open(path, None).err().is_some_and(|e| e.to_string() == "err.discimg_password")
}

pub fn open(path: &Path, password: Option<&str>) -> Result<Packed> {
    let mut f = File::open(path).map_err(|_| anyhow!("err.discimg_missing: {}", path.display()))?;
    let mut h = [0u8; 76];
    f.read_exact(&mut h).map_err(|_| anyhow!("err.discimg_unknown"))?;
    let gbi = match &h[0..16] {
        s if s.starts_with(b"DAA\0") => false,
        s if s.starts_with(b"GBI\0") => true,
        _ => bail!("err.discimg_unknown"),
    };
    let table_at = le32(&h, 16);
    let version = le32(&h, 20);
    let mut data_at = le32(&h, 24);
    let raw_chunk = le32(&h, 36);
    let len = le64(&h, 40);
    let crc = u32::from_le_bytes(h[72..76].try_into().unwrap());
    let bit_settings = h[61];
    let x86 = h[62] == 1;
    let lzma_props: [u8; 5] = h[63..68].try_into().unwrap();
    let (chunk_size, obf_bits, obf_table) = match version {
        0x100 => (raw_chunk, false, false),
        0x110 => {
            data_at &= 0x00FF_FFFF;
            let size = (raw_chunk & 0xFFF) << 14;
            let mut swap = (raw_chunk >> 0x17) & 3;
            if gbi {
                swap ^= 1;
            }
            if raw_chunk & 0x4000 != 0 || swap != 0 {
                bail!("err.discimg_unsupported: DAA {raw_chunk:#x}");
            }
            (size, raw_chunk & 0x20000 != 0, raw_chunk & 0x800_0000 != 0)
        }
        _ => bail!("err.discimg_unsupported: DAA {version:#x}"),
    };
    if chunk_size == 0 || len == 0 || table_at < 76 || data_at <= table_at {
        bail!("err.discimg_damaged");
    }
    // Descriptions entre l'en-tête et la table : découpage, chiffrement.
    let mut parts_count = 1usize;
    let mut crypt = None;
    let mut at = 76u64;
    f.seek(SeekFrom::Start(at))?;
    while at + 8 <= table_at {
        let mut dh = [0u8; 8];
        f.read_exact(&mut dh)?;
        let kind = le32(&dh, 0);
        let dlen = le32(&dh, 4).saturating_sub(8);
        let mut body = vec![0u8; dlen as usize];
        f.read_exact(&mut body).map_err(|_| anyhow!("err.discimg_damaged"))?;
        match kind {
            2 if body.len() >= 4 => parts_count = le32(&body, 0).max(1) as usize,
            3 if body.len() >= 136 => {
                let Some(pw) = password.filter(|p| !p.is_empty()) else { bail!("err.discimg_password") };
                let c = Crypt::new(pw.as_bytes());
                let key = c.block(&body[8..136]);
                if crc32(&key) as u64 != le32(&body, 4) {
                    bail!("err.discimg_bad_password");
                }
                crypt = Some(c);
            }
            _ => {}
        }
        at += 8 + dlen;
    }
    // Table des morceaux.
    let mut t = vec![0u8; (data_at - table_at) as usize];
    f.seek(SeekFrom::Start(table_at))?;
    f.read_exact(&mut t).map_err(|_| anyhow!("err.discimg_damaged"))?;
    if gbi {
        let k = (t.len() / 4) as u8;
        for b in t.iter_mut() {
            *b = b.wrapping_sub(crc as u8) ^ k;
        }
    } else if obf_table {
        let sectors = len / 2048;
        let a = (sectors >> 8) as u8;
        let mut c = sectors as u8;
        for b in t.iter_mut() {
            *b = b.wrapping_sub(c);
            c = c.wrapping_add(a);
        }
    }
    let mut chunks = Vec::new();
    let mut offset = 0u64;
    if version == 0x100 {
        for e in t.chunks_exact(3) {
            let l = ((e[0] as u64) << 16) | ((e[2] as u64) << 8) | e[1] as u64;
            chunks.push(Chunk { offset, len: l, comp: Comp::Zlib });
            offset += l;
        }
    } else {
        let bt = (bit_settings & 7) as u32;
        let mut bl = (bit_settings >> 3) as u32;
        if bl != 0 {
            bl += 10;
        } else {
            let mut v = chunk_size;
            while v > bt as u64 {
                bl += 1;
                v >>= 1;
            }
        }
        let n = t.len() * 8 / (bt + bl) as usize;
        let mut bit = 0usize;
        for _ in 0..n {
            let l = read_bits(&t, bit, bl, obf_bits) + 5;
            bit += bl as usize;
            let ty = read_bits(&t, bit, bt, obf_bits);
            bit += bt as usize;
            let comp = if l >= chunk_size {
                Comp::None
            } else {
                match ty {
                    0 => Comp::Lzma,
                    1 => Comp::Zlib,
                    _ => bail!("err.discimg_unsupported: DAA {ty}"),
                }
            };
            chunks.push(Chunk { offset, len: l, comp });
            offset += l;
        }
    }
    let needed = len.div_ceil(chunk_size) as usize;
    if chunks.len() < needed {
        bail!("err.discimg_damaged");
    }
    chunks.truncate(needed);
    // Fichiers : le premier, puis « DAA VOL » / « GBI VOL ».
    let mut parts = Vec::new();
    let first_len = f.metadata()?.len();
    parts.push(Part { path: path.to_path_buf(), data_at, start: 0, end: first_len - data_at });
    for i in 1..parts_count {
        let p = part_name(path, i);
        let mut g = File::open(&p).map_err(|_| anyhow!("err.discimg_missing: {}", p.display()))?;
        let mut ph = [0u8; 40];
        g.read_exact(&mut ph).map_err(|_| anyhow!("err.discimg_damaged"))?;
        if !(ph.starts_with(b"DAA VOL") || ph.starts_with(b"GBI VOL")) {
            bail!("err.discimg_damaged");
        }
        let d = le32(&ph, 16) & 0x00FF_FFFF;
        let l = g.metadata()?.len();
        let start = parts.last().map(|x: &Part| x.end).unwrap_or(0);
        parts.push(Part { path: p, data_at: d, start, end: start + l - d });
    }
    let src = DaaSource { name: path.display().to_string(), parts, chunks, chunk_size, len, lzma_props, x86, crypt, cache: Mutex::new((usize::MAX, Vec::new())) };
    // Vérification : le premier morceau se décompresse.
    src.chunk(0)?;
    Ok(Packed::new(src))
}

impl DaaSource {
    /// Octets compressés à `offset` (à travers les fichiers d'une image découpée).
    fn raw(&self, mut offset: u64, mut len: u64) -> Result<Vec<u8>> {
        let mut out = Vec::with_capacity(len as usize);
        while len > 0 {
            let p = self.parts.iter().find(|p| offset >= p.start && offset < p.end).ok_or_else(|| anyhow!("err.discimg_cut: {}", self.name))?;
            let n = len.min(p.end - offset);
            let mut f = File::open(&p.path)?;
            f.seek(SeekFrom::Start(p.data_at + offset - p.start))?;
            let at = out.len();
            out.resize(at + n as usize, 0);
            f.read_exact(&mut out[at..]).map_err(|_| anyhow!("err.discimg_cut: {}", self.name))?;
            offset += n;
            len -= n;
        }
        Ok(out)
    }

    fn chunk(&self, i: usize) -> Result<Vec<u8>> {
        let c = self.chunks[i];
        let want = if i == self.chunks.len() - 1 && self.len % self.chunk_size != 0 { self.len % self.chunk_size } else { self.chunk_size } as usize;
        let mut raw = self.raw(c.offset, c.len)?;
        if let Some(k) = &self.crypt {
            k.buffer(&mut raw);
        }
        let mut out = vec![0u8; want];
        match c.comp {
            Comp::None => {
                let n = (c.len as usize).saturating_sub(4).min(raw.len()).min(want);
                out[..n].copy_from_slice(&raw[..n]);
            }
            Comp::Zlib => {
                let mut d = flate2::read::DeflateDecoder::new(&raw[..]);
                d.read_exact(&mut out).map_err(|_| anyhow!("err.discimg_damaged"))?;
            }
            Comp::Lzma => {
                use liblzma::stream::{Action, Filters, Status, Stream};
                let mut filters = Filters::new();
                if self.x86 {
                    filters.x86();
                }
                filters.lzma1_properties(&self.lzma_props).map_err(|_| anyhow!("err.discimg_damaged"))?;
                let mut s = Stream::new_raw_decoder(&filters).map_err(|_| anyhow!("err.discimg_damaged"))?;
                let mut dec = Vec::with_capacity(want);
                let mut input = &raw[..];
                loop {
                    let (i0, o0) = (s.total_in(), dec.len());
                    let st = s.process_vec(input, &mut dec, Action::Run).map_err(|_| anyhow!("err.discimg_damaged"))?;
                    input = &input[(s.total_in() - i0) as usize..];
                    if st == Status::StreamEnd || dec.len() >= want {
                        break;
                    }
                    if dec.len() == o0 && s.total_in() == i0 {
                        // Plus rien en entrée : fin du flux (sans marque de fin).
                        let _ = s.process_vec(&[], &mut dec, Action::Finish);
                        break;
                    }
                }
                if dec.len() < want && i != self.chunks.len() - 1 {
                    bail!("err.discimg_damaged");
                }
                let n = dec.len().min(want);
                out[..n].copy_from_slice(&dec[..n]);
            }
        }
        Ok(out)
    }
}

impl Source for DaaSource {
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
        let i = (pos / self.chunk_size) as usize;
        let mut g = self.cache.lock().unwrap();
        if g.0 != i {
            g.1 = self.chunk(i)?;
            g.0 = i;
        }
        let at = (pos % self.chunk_size) as usize;
        let n = (g.1.len() - at).min(buf.len());
        buf[..n].copy_from_slice(&g.1[at..at + n]);
        Ok(n)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    /// Une image DAA d'essai, format 1 (zlib) ou 2 (LZMA, avec ou sans filtre x86).
    pub fn make(iso: &[u8], v2: bool, x86: bool) -> Vec<u8> {
        let chunk = if v2 { 1u64 << 14 } else { 16384 };
        let mut parts: Vec<Vec<u8>> = Vec::new();
        for part in iso.chunks(chunk as usize) {
            if v2 {
                let mut filters = liblzma::stream::Filters::new();
                let mut opts = liblzma::stream::LzmaOptions::new_preset(6).unwrap();
                opts.dict_size(1 << 16);
                if x86 {
                    filters.x86();
                }
                filters.lzma1(&opts);
                let mut s = liblzma::stream::Stream::new_raw_encoder(&filters).unwrap();
                let mut out = Vec::with_capacity(part.len() + 1024);
                s.process_vec(part, &mut out, liblzma::stream::Action::Finish).unwrap();
                while s.process_vec(&[], &mut out, liblzma::stream::Action::Finish).unwrap() != liblzma::stream::Status::StreamEnd {
                    out.reserve(4096);
                }
                parts.push(out);
            } else {
                let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                e.write_all(part).unwrap();
                parts.push(e.finish().unwrap());
            }
        }
        // Propriétés LZMA (lc=3, lp=0, pb=2, dictionnaire 64 Kio).
        let props: [u8; 5] = [93, 0, 0, 1, 0];
        let mut table = Vec::new();
        if v2 {
            // 22 bits de longueur (bit_settings = (22-10)<<3 | 2), 2 bits de genre (0 : LZMA).
            let mut bits: Vec<bool> = Vec::new();
            for p in &parts {
                let l = p.len() as u64 - 5;
                for k in 0..22 {
                    bits.push(l >> k & 1 != 0);
                }
                bits.extend([false, false]);
            }
            for byte in bits.chunks(8) {
                table.push(byte.iter().enumerate().fold(0u8, |a, (k, &b)| a | ((b as u8) << k)));
            }
        } else {
            for p in &parts {
                let l = p.len() as u32;
                table.extend([(l >> 16) as u8, l as u8, (l >> 8) as u8]);
            }
        }
        let mut h = vec![0u8; 76];
        h[0..3].copy_from_slice(b"DAA");
        h[16..20].copy_from_slice(&76u32.to_le_bytes());
        h[20..24].copy_from_slice(&(if v2 { 0x110u32 } else { 0x100 }).to_le_bytes());
        h[24..28].copy_from_slice(&((76 + table.len()) as u32).to_le_bytes());
        h[36..40].copy_from_slice(&(if v2 { 1u32 } else { chunk as u32 }).to_le_bytes());
        h[40..48].copy_from_slice(&(iso.len() as u64).to_le_bytes());
        h[61] = (12 << 3) | 2;
        h[62] = x86 as u8;
        h[63..68].copy_from_slice(&props);
        let mut out = h;
        out.extend(table);
        for p in parts {
            out.extend(p);
        }
        out
    }

    #[test]
    fn password_tables() {
        // Une table est une permutation des 2×n demi-octets.
        let c = Crypt::new(b"secret");
        for n in [1usize, 7, 32, 33, 64, 128] {
            let mut seen = vec![false; 2 * n];
            for &v in &c.tables[n - 1][..2 * n] {
                assert!(!seen[v as usize], "{n}");
                seen[v as usize] = true;
            }
        }
    }
}
