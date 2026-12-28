//! MDX et MDS version 2 (DAEMON Tools, Alcohol 2.0) : la description du disque est compressée (zlib) et
//! chiffrée (AES-256) ; les données des pistes peuvent l'être aussi (AES-256 en mode LRW, avec ou sans mot
//! de passe), et compressées par groupes de secteurs. Dans un .mdx, tout est dans un seul fichier ; un .mds
//! version 2 garde les données à côté (.mdf).
//! Le format a été décrit par les programmes libres mdsx et CDEmu (libMirage) ; aucun code n'en est repris.

use super::{Data, Layout, Mode, Packed, Seg, Source, Track};
use aes::cipher::{generic_array::GenericArray, BlockDecrypt, KeyInit};
use anyhow::{anyhow, bail, Result};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const SIGN: &[u8; 16] = b"MEDIA DESCRIPTOR";
/// En-tête de chiffrement : 64 octets de sel, puis 448 octets chiffrés.
const HEADER: usize = 512;
const SALT: usize = 64;
/// « TRUE » : la marque d'un en-tête bien déchiffré.
const MAGIC: u32 = 0x5452_5545;

fn le16(b: &[u8], at: usize) -> Result<u64> {
    b.get(at..at + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u64).ok_or_else(|| anyhow!("err.discimg_damaged"))
}
fn le32(b: &[u8], at: usize) -> Result<u64> {
    b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()) as u64).ok_or_else(|| anyhow!("err.discimg_damaged"))
}
fn le64(b: &[u8], at: usize) -> Result<u64> {
    b.get(at..at + 8).map(|x| u64::from_le_bytes(x.try_into().unwrap())).ok_or_else(|| anyhow!("err.discimg_damaged"))
}

/// Multiplication par x dans GF(2^128) (polynôme x^128 + x^7 + x^2 + x + 1, bit de poids fort = x^127).
fn mulx(v: u128) -> u128 {
    (v << 1) ^ if v >> 127 == 1 { 0x87 } else { 0 }
}

/// AES-256 en mode LRW : chaque bloc de 16 octets est mélangé à K × n (n : son numéro).
pub struct Lrw {
    aes: aes::Aes256,
    /// K × x^j.
    pow: [u128; 64],
    /// K × (2^(j+1) − 1) : ce qui change entre les blocs n et n+1 quand n finit par j+1 bits à 1.
    step: [u128; 64],
}

impl Lrw {
    /// `key` : 16 octets de la clé de mélange, puis (à 32) les 32 octets de la clé AES.
    pub fn new(key: &[u8]) -> Self {
        let mut pow = [0u128; 64];
        pow[0] = u128::from_be_bytes(key[0..16].try_into().unwrap());
        for j in 1..64 {
            pow[j] = mulx(pow[j - 1]);
        }
        let mut step = [0u128; 64];
        let mut acc = 0;
        for j in 0..64 {
            acc ^= pow[j];
            step[j] = acc;
        }
        Lrw { aes: aes::Aes256::new_from_slice(&key[32..64]).unwrap(), pow, step }
    }

    fn tweak(&self, n: u64) -> u128 {
        (0..64).filter(|j| n >> j & 1 == 1).fold(0, |a, j| a ^ self.pow[j])
    }

    /// Déchiffre les blocs entiers de `data` (le reste est laissé tel quel), le premier ayant le numéro `n`.
    pub fn decrypt(&self, data: &mut [u8], mut n: u64) {
        let mut t = self.tweak(n);
        let len = data.len() & !15;
        for b in data[..len].chunks_exact_mut(16) {
            let tb = t.to_be_bytes();
            b.iter_mut().zip(tb).for_each(|(x, y)| *x ^= y);
            self.aes.decrypt_block(GenericArray::from_mut_slice(b));
            b.iter_mut().zip(tb).for_each(|(x, y)| *x ^= y);
            t ^= self.step[n.trailing_ones() as usize];
            n += 1;
        }
    }
}

/// AES-256 en mode CBC, avec le « blanchiment » des programmes de DAEMON Tools (vecteur : `iv[0..16]`).
fn cbc_decrypt(key: &[u8], iv: &[u8], data: &mut [u8]) {
    let aes = aes::Aes256::new_from_slice(key).unwrap();
    let w: [u8; 8] = iv[8..16].try_into().unwrap();
    let mut prev: [u8; 16] = iv[0..16].try_into().unwrap();
    for b in data.chunks_exact_mut(16) {
        b.iter_mut().enumerate().for_each(|(i, x)| *x ^= w[i % 8]);
        let ct: [u8; 16] = b.try_into().unwrap();
        aes.decrypt_block(GenericArray::from_mut_slice(b));
        b.iter_mut().zip(prev).for_each(|(x, y)| *x ^= y);
        prev = ct;
    }
}

/// PBKDF2 avec HMAC-RIPEMD-160, 2000 tours : les 64 premiers octets de la clé.
fn derive(password: &[u8], salt: &[u8]) -> [u8; 64] {
    use hmac::{Hmac, Mac};
    let mac = <Hmac<ripemd::Ripemd160> as Mac>::new_from_slice(password).unwrap();
    let mut out = [0u8; 80];
    for (i, block) in out.chunks_exact_mut(20).enumerate() {
        let mut u = mac.clone().chain_update(salt).chain_update(((i + 1) as u32).to_be_bytes()).finalize().into_bytes();
        let mut t = u;
        for _ in 1..2000 {
            u = mac.clone().chain_update(u).finalize().into_bytes();
            t.iter_mut().zip(u).for_each(|(a, b)| *a ^= b);
        }
        block.copy_from_slice(&t);
    }
    out[..64].try_into().unwrap()
}

/// Le « mot de passe » tiré du sel, pour ce qui est chiffré sans mot de passe choisi.
pub fn salt_password(salt: &[u8]) -> [u8; SALT] {
    let mut m = super::ecm::edc(&salt[..SALT]) ^ 0x5673_72ff;
    let mut out = [0u8; SALT];
    for (i, w) in salt[..SALT].chunks_exact(4).enumerate() {
        m = m.wrapping_mul(0x35e8_5a6d).wrapping_add(0x1548_dce9);
        let mut v = (u32::from_le_bytes(w.try_into().unwrap()) ^ m ^ 0xec56_4717).to_le_bytes();
        v.iter_mut().filter(|b| **b == 0).for_each(|b| *b = 0x5f);
        out[i * 4..i * 4 + 4].copy_from_slice(&v);
    }
    out
}

/// Déchiffre un en-tête de 512 octets (`main` : celui de la description, en CBC ; sinon celui des
/// données, en LRW) ; faux si ce n'est pas le bon mot de passe.
fn open_header(h: &mut [u8], password: Option<&[u8]>, main: bool) -> bool {
    let salted = salt_password(&h[..SALT]);
    let key = derive(password.unwrap_or(&salted), &h[..SALT]);
    if main {
        cbc_decrypt(&key[32..64], &key[0..16], &mut h[SALT..HEADER]);
    } else {
        Lrw::new(&key).decrypt(&mut h[SALT..HEADER], 1);
    }
    le32(h, 68).ok() == Some(MAGIC as u64) && le16(h, 74).ok() == Some(256) && le32(h, 64).ok() == Some(crc32fast::hash(&h[80..336]) as u64)
}

/// La description du disque, déchiffrée et décompressée (précédée des 18 premiers octets du fichier, comme
/// le supposent les positions qu'elle contient) ; vrai si c'est un .mdx (données dans le même fichier).
fn descriptor(path: &Path) -> Result<(Vec<u8>, bool)> {
    let mut f = File::open(path).map_err(|_| anyhow!("err.discimg_missing: {}", path.display()))?;
    let mut head = [0u8; 64];
    f.read_exact(&mut head).map_err(|_| anyhow!("err.discimg_unknown"))?;
    if &head[..16] != SIGN || head[16] != 2 {
        bail!("err.discimg_unknown");
    }
    let enc = le32(&head, 44)?;
    let mdx = enc == 0xFFFF_FFFF;
    let (desc_at, desc_len, header_at) = if mdx {
        let (at, len) = (le64(&head, 48)?, le64(&head, 56)?);
        let len = len.checked_sub(SALT as u64).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
        (at, len, at + len)
    } else {
        (48, enc.checked_sub(48).ok_or_else(|| anyhow!("err.discimg_damaged"))?, enc)
    };
    let mut h = vec![0u8; HEADER];
    f.seek(SeekFrom::Start(header_at))?;
    f.read_exact(&mut h).map_err(|_| anyhow!("err.discimg_damaged"))?;
    if !open_header(&mut h, None, true) {
        bail!("err.discimg_damaged");
    }
    let (packed, size) = (le32(&h, 336)?, le32(&h, 340)?);
    if desc_len != packed.div_ceil(16) * 16 || desc_len > 64 << 20 || size > 256 << 20 {
        bail!("err.discimg_damaged");
    }
    let mut d = vec![0u8; desc_len as usize];
    f.seek(SeekFrom::Start(desc_at))?;
    f.read_exact(&mut d).map_err(|_| anyhow!("err.discimg_damaged"))?;
    for part in d.chunks_mut(512) {
        cbc_decrypt(&h[112..144], &h[80..96], part);
    }
    let mut out = head[..18].to_vec();
    out.resize(18 + size as usize, 0);
    flate2::read::ZlibDecoder::new(&d[..packed as usize]).read_exact(&mut out[18..]).map_err(|_| anyhow!("err.discimg_damaged"))?;
    Ok((out, mdx))
}

/// La clé des données chiffrées : sans mot de passe d'abord (certains disques protégés), sinon avec.
fn data_key(d: &[u8], password: Option<&str>) -> Result<Option<Vec<u8>>> {
    let at = le32(d, 88)? as usize;
    if at == 0 {
        return Ok(None);
    }
    let h0 = d.get(at..at + HEADER).filter(|_| d.len() == at + HEADER).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
    let mut h = h0.to_vec();
    if open_header(&mut h, None, false) {
        return Ok(Some(h[80..336].to_vec()));
    }
    let Some(pw) = password.filter(|p| !p.is_empty()) else { bail!("err.discimg_password") };
    let mut h = h0.to_vec();
    if !open_header(&mut h, Some(pw.as_bytes()), false) {
        bail!("err.discimg_bad_password");
    }
    Ok(Some(h[80..336].to_vec()))
}

/// L'image demande-t-elle un mot de passe ?
pub fn needs_password(path: &Path) -> bool {
    descriptor(path).ok().is_some_and(|(d, _)| matches!(data_key(&d, None), Err(e) if e.to_string() == "err.discimg_password"))
}

#[derive(Clone, Copy)]
enum Group {
    /// Gardé tel quel, à cette position (depuis le début des données).
    Plain(u64),
    /// Tous les octets valent ceci.
    Fill(u8),
    /// Compressé (deflate), à cette position, de cette taille.
    Deflate(u64, u64),
}

/// Les données d'une piste (ou d'un de ses fichiers), décompressées et déchiffrées à la demande.
struct MdxSource {
    path: PathBuf,
    offset: u64,
    sector: u64,
    sectors: u64,
    /// Secteurs par groupe (1 sans compression).
    group: u64,
    table: Option<Vec<Group>>,
    lrw: Option<Arc<Lrw>>,
    cache: Mutex<(u64, Vec<u8>)>,
}

impl MdxSource {
    fn load(&self, g: u64) -> Result<Vec<u8>> {
        let last = g + 1 == self.sectors.div_ceil(self.group);
        let n = if last && self.sectors % self.group != 0 { self.sectors % self.group } else { self.group };
        let len = (n * self.sector) as usize;
        let read = |at: u64, size: usize| -> Result<Vec<u8>> {
            let mut f = File::open(&self.path).map_err(|_| anyhow!("err.discimg_missing: {}", self.path.display()))?;
            f.seek(SeekFrom::Start(self.offset + at))?;
            let mut b = vec![0u8; size];
            f.read_exact(&mut b).map_err(|_| anyhow!("err.discimg_cut: {}", self.path.display()))?;
            if let Some(l) = &self.lrw {
                l.decrypt(&mut b, 1 + g * self.group * (self.sector & !15) / 16);
            }
            Ok(b)
        };
        let entry = match &self.table {
            Some(t) => *t.get(g as usize).ok_or_else(|| anyhow!("err.discimg_damaged"))?,
            None => Group::Plain(g * self.sector),
        };
        match entry {
            Group::Plain(at) => read(at, len),
            Group::Fill(v) => Ok(vec![v; len]),
            Group::Deflate(at, size) => {
                let z = read(at, size as usize)?;
                let mut out = vec![0u8; len];
                flate2::read::DeflateDecoder::new(&z[..]).read_exact(&mut out).map_err(|_| anyhow!("err.discimg_damaged"))?;
                Ok(out)
            }
        }
    }
}

impl Source for MdxSource {
    fn len(&self) -> u64 {
        self.sectors * self.sector
    }
    fn name(&self) -> String {
        self.path.display().to_string()
    }
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> Result<usize> {
        if pos >= self.len() || buf.is_empty() {
            return Ok(0);
        }
        let size = self.group * self.sector;
        let g = pos / size;
        let mut c = self.cache.lock().unwrap();
        if c.0 != g || c.1.is_empty() {
            *c = (g, self.load(g)?);
        }
        let at = (pos - g * size) as usize;
        let n = (c.1.len().saturating_sub(at)).min(buf.len());
        buf[..n].copy_from_slice(&c.1[at..at + n]);
        Ok(n)
    }
}

/// La table des groupes de secteurs (compressée en zlib) : genre et position de chaque groupe.
fn read_table(path: &Path, at: u64, groups: u64, group: u64, sector: u64) -> Result<Vec<Group>> {
    let mut f = File::open(path)?;
    f.seek(SeekFrom::Start(at))?;
    let mut z = Vec::new();
    f.take((groups + 0x800) * 2).read_to_end(&mut z)?;
    let mut raw = vec![0u8; groups as usize * 2];
    flate2::read::ZlibDecoder::new(&z[..]).read_exact(&mut raw).map_err(|_| anyhow!("err.discimg_damaged"))?;
    let mut pos = 0;
    Ok(raw
        .chunks_exact(2)
        .map(|v| match u16::from_le_bytes([v[0], v[1]]) {
            0 => {
                pos += group * sector;
                Group::Plain(pos - group * sector)
            }
            v if v & 0x8000 != 0 => Group::Fill(v as u8),
            v => {
                pos += v as u64;
                Group::Deflate(pos - v as u64, v as u64)
            }
        })
        .collect())
}

pub fn parse(path: &Path, password: Option<&str>) -> Result<Layout> {
    let (d, mdx) = descriptor(path)?;
    let dvd = match le16(&d, 18)? {
        0 => false,
        3 => true,
        m => bail!("err.discimg_unsupported: MDX {m}"),
    };
    let minor = d[17];
    let key = data_key(&d, password)?;
    let lrw = key.map(|k| Arc::new(Lrw::new(&k)));
    let sessions_at = le32(&d, 80)? as usize;
    let mut tracks: Vec<Track> = Vec::new();
    for s in 0..le16(&d, 20)? as usize {
        let sb = sessions_at + s * 32;
        let mut previous_end = le64(&d, sb)? as i64;
        let session = le16(&d, sb + 8)? as u32;
        let blocks = *d.get(sb + 10).ok_or_else(|| anyhow!("err.discimg_damaged"))? as usize;
        let tracks_at = le32(&d, sb + 20)? as usize;
        for i in 0..blocks {
            let tb = d.get(tracks_at + i * 80..tracks_at + i * 80 + 80).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
            let point = tb[4] as u32;
            if !(1..=99).contains(&point) {
                continue;
            }
            // Ce que contient chaque secteur : genre (3 bits), puis sync, en-tête, sous-en-tête, codes.
            let (kind, edc, header, subheader, sync) = (tb[0] & 7, tb[0] & 8 != 0, tb[0] & 0x20 != 0, tb[0] & 0x40 != 0, tb[0] & 0x80 != 0);
            let lead = if sync { 12 } else { 0 } + if header { 4 } else { 0 };
            let (mode, lead, tail) = match kind {
                1 => (Mode::Audio, 0, 0),
                2 if sync && header && edc => (Mode::Mode1Raw, 0, 0),
                2 => (Mode::Mode1, lead, if edc { 288 } else { 0 }),
                3 if sync && header => (Mode::Mode2Raw, 0, 0),
                3 => (Mode::Mode2, lead, 0),
                4 if sync && header && subheader && edc => (Mode::Mode2Raw, 0, 0),
                4 => (Mode::Mode2Form1, lead + if subheader { 8 } else { 0 }, if edc { 280 } else { 0 }),
                5 if sync && header && subheader && edc => (Mode::Mode2Raw, 0, 0),
                5 => (Mode::Mode2Form2, lead + if subheader { 8 } else { 0 }, if edc { 4 } else { 0 }),
                _ => bail!("err.discimg_unsupported: MDX {kind}"),
            };
            let main = lead + mode.size() + tail;
            let sector = le16(tb, 16)?;
            let sub = if minor == 0 {
                match sector.checked_sub(main) {
                    Some(s @ (0 | 16 | 96)) => s,
                    _ => bail!("err.discimg_damaged"),
                }
            } else {
                match (tb[1] >> 3) & 7 {
                    0 => 0,
                    1 => 96,
                    2 => 16,
                    c => bail!("err.discimg_unsupported: MDX sub {c}"),
                }
            };
            if main + sub != sector {
                bail!("err.discimg_damaged");
            }
            let extra_at = le32(tb, 12)? as usize;
            let (pregap, length) = if !dvd && extra_at != 0 { (le32(&d, extra_at)?, le32(&d, extra_at + 4)?) } else { (0, le64(tb, 64)?) };
            let mut t = Track::new(point, session.max(1), mode, tail + sub);
            t.lead = lead;
            let ctl = tb[2] & 0x0F;
            t.preemph = ctl & 1 != 0;
            t.copy = ctl & 2 != 0;
            t.four_ch = ctl & 8 != 0;
            // Le prégap est dans les données quand la piste commence où finit la précédente.
            if pregap > 0 && point > 1 && le64(tb, 56)? as i64 == previous_end {
                t.pregap = pregap;
            } else {
                t.zero_pregap = if tracks.is_empty() { pregap.saturating_sub(150) } else { pregap };
            }
            let footers_at = le32(tb, 52)? as usize;
            if footers_at == 0 {
                bail!("err.discimg_damaged");
            }
            for j in 0..le32(tb, 48)?.max(1) as usize {
                let fb = footers_at + j * 32;
                let file = if mdx {
                    path.to_path_buf()
                } else {
                    let name = super::mds::read_name(&d, le32(&d, fb)? as usize, true);
                    super::mds::data_name(path, &name)
                };
                let offset = if j == 0 { le64(tb, 40)? } else { 0 };
                let sectors = le64(&d, fb + 16)?;
                let compressed = d.get(fb + 4).is_some_and(|f| f & 1 != 0);
                if !compressed && lrw.is_none() {
                    t.segs.push(Seg::File { path: file, offset, bytes: sectors * sector, big_endian: false });
                    continue;
                }
                let group = if compressed { le32(&d, fb + 12)?.max(1) } else { 1 };
                let table = if compressed { Some(read_table(&file, offset + le64(&d, fb + 24)?, sectors.div_ceil(group), group, sector)?) } else { None };
                let src = MdxSource { path: file, offset, sector, sectors, group, table, lrw: lrw.clone(), cache: Mutex::new((0, Vec::new())) };
                t.segs.push(Data::Packed(Packed::new(src)).seg(0, sectors * sector, false));
            }
            previous_end += (pregap + length) as i64;
            tracks.push(t);
        }
    }
    Ok(Layout { format: "mdx", tracks, catalog: None })
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use aes::cipher::BlockEncrypt;
    use std::io::Write;

    fn lrw_encrypt(key: &[u8], data: &mut [u8], mut n: u64) {
        let l = Lrw::new(key);
        let len = data.len() & !15;
        for b in data[..len].chunks_exact_mut(16) {
            let tb = l.tweak(n).to_be_bytes();
            b.iter_mut().zip(tb).for_each(|(x, y)| *x ^= y);
            l.aes.encrypt_block(GenericArray::from_mut_slice(b));
            b.iter_mut().zip(tb).for_each(|(x, y)| *x ^= y);
            n += 1;
        }
    }

    fn cbc_encrypt(key: &[u8], iv: &[u8], data: &mut [u8]) {
        let aes = aes::Aes256::new_from_slice(key).unwrap();
        let mut prev: [u8; 16] = iv[0..16].try_into().unwrap();
        for b in data.chunks_exact_mut(16) {
            b.iter_mut().zip(prev).for_each(|(x, y)| *x ^= y);
            aes.encrypt_block(GenericArray::from_mut_slice(b));
            prev = b.try_into().unwrap();
            b.iter_mut().enumerate().for_each(|(i, x)| *x ^= iv[8 + i % 8]);
        }
    }

    /// Un en-tête de chiffrement de 512 octets, chiffré (`main` : CBC, sinon LRW).
    fn header(seed: u8, key_data: &[u8], packed: u32, size: u32, password: Option<&str>, main: bool) -> Vec<u8> {
        let mut h = vec![0u8; HEADER];
        for (i, b) in h[..SALT].iter_mut().enumerate() {
            *b = (i as u8).wrapping_mul(29).wrapping_add(seed);
        }
        h[64..68].copy_from_slice(&crc32fast::hash(key_data).to_le_bytes());
        h[68..72].copy_from_slice(&MAGIC.to_le_bytes());
        h[72..74].copy_from_slice(&1u16.to_le_bytes());
        h[74..76].copy_from_slice(&256u16.to_le_bytes());
        h[80..336].copy_from_slice(key_data);
        h[336..340].copy_from_slice(&packed.to_le_bytes());
        h[340..344].copy_from_slice(&size.to_le_bytes());
        let salted = salt_password(&h[..SALT]);
        let key = derive(password.map(|p| p.as_bytes()).unwrap_or(&salted), &h[..SALT]);
        let (salt, body) = h.split_at_mut(SALT);
        let _ = salt;
        if main {
            cbc_encrypt(&key[32..64], &key[0..16], body);
        } else {
            lrw_encrypt(&key, body, 1);
        }
        h
    }

    pub struct Piste {
        /// 1 : musique (2352) ; 2 : données mode 1 (2048).
        pub kind: u8,
        pub data: Vec<u8>,
        pub pregap: u32,
        /// Le prégap est-il dans les données (avant elles, dans `data`) ?
        pub pregap_in_data: bool,
    }

    /// Une image MDX (ou MDS version 2 + .mdf si `mdf` est donné) ; `group` : secteurs par groupe compressé
    /// (0 : pas de compression) ; `encrypt` : données chiffrées (Some("") : sans mot de passe choisi).
    pub fn make(pistes: &[Piste], group: u32, encrypt: Option<&str>, mdf: Option<&str>) -> (Vec<u8>, Vec<u8>) {
        let data_key: Vec<u8> = (0..256u32).map(|i| (i * 7 + 3) as u8).collect();
        let desc_key: Vec<u8> = (0..256u32).map(|i| (i * 13 + 5) as u8).collect();
        let start = if mdf.is_some() { 0 } else { 64u64 };
        let mut body: Vec<u8> = Vec::new();
        let mut blocks: Vec<(u64, u64, u64)> = Vec::new(); // (position, table, secteurs)
        for p in pistes {
            let sector = if p.kind == 1 { 2352 } else { 2048 };
            let at = start + body.len() as u64;
            let sectors = p.data.len() as u64 / sector;
            let crypt = |b: &mut [u8], first_sector: u64| {
                if encrypt.is_some() {
                    lrw_encrypt(&data_key, b, 1 + first_sector * (sector & !15) / 16);
                }
            };
            let mut out = Vec::new();
            let mut table_at = 0;
            if group == 0 {
                for (i, s) in p.data.chunks(sector as usize).enumerate() {
                    let mut s = s.to_vec();
                    crypt(&mut s, i as u64);
                    out.extend(s);
                }
            } else {
                let mut values = Vec::new();
                for (g, part) in p.data.chunks(group as usize * sector as usize).enumerate() {
                    let first = g as u64 * group as u64;
                    if part.iter().all(|&b| b == part[0]) {
                        values.push(0x8000 | part[0] as u16);
                        continue;
                    }
                    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                    e.write_all(part).unwrap();
                    let mut z = e.finish().unwrap();
                    if z.len() < part.len() && z.len() < 0x8000 {
                        crypt(&mut z, first);
                        values.push(z.len() as u16);
                        out.extend(z);
                    } else {
                        let mut s = part.to_vec();
                        crypt(&mut s, first);
                        values.push(0);
                        out.extend(s);
                    }
                }
                table_at = out.len() as u64;
                let raw: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
                let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
                e.write_all(&raw).unwrap();
                out.extend(e.finish().unwrap());
            }
            blocks.push((at, table_at, sectors));
            body.extend(out);
        }
        // La description (positions comptées avec les 18 premiers octets).
        let mut d = vec![0u8; 96];
        d[0..16].copy_from_slice(SIGN);
        d[16] = 2;
        d[17] = 1;
        d[20..22].copy_from_slice(&1u16.to_le_bytes());
        let sessions_at = 96u32;
        d[80..84].copy_from_slice(&sessions_at.to_le_bytes());
        let blocks_at = sessions_at + 32;
        let n = pistes.len() as u32 + 3;
        let extra_at = blocks_at + n * 80;
        let footer_at = extra_at + pistes.len() as u32 * 8;
        let name_at = footer_at + pistes.len() as u32 * 32;
        let mut s = vec![0u8; 32];
        s[0..8].copy_from_slice(&(-150i64).to_le_bytes());
        s[8..10].copy_from_slice(&1u16.to_le_bytes());
        s[10] = n as u8;
        s[11] = 3;
        s[12..14].copy_from_slice(&1u16.to_le_bytes());
        s[14..16].copy_from_slice(&(pistes.len() as u16).to_le_bytes());
        s[20..24].copy_from_slice(&blocks_at.to_le_bytes());
        d.extend(s);
        for point in [0xA0u8, 0xA1, 0xA2] {
            let mut b = vec![0u8; 80];
            b[2] = 0x14;
            b[4] = point;
            d.extend(b);
        }
        let mut previous_end = -150i64;
        let mut extras = Vec::new();
        for (i, p) in pistes.iter().enumerate() {
            let (at, table, sectors) = blocks[i];
            let mut b = vec![0u8; 80];
            b[0] = if p.kind == 1 { 0xE9 } else { 2 };
            b[2] = if p.kind == 1 { 0x10 } else { 0x14 };
            b[4] = i as u8 + 1;
            b[12..16].copy_from_slice(&(extra_at + i as u32 * 8).to_le_bytes());
            b[16..18].copy_from_slice(&(if p.kind == 1 { 2352u16 } else { 2048 }).to_le_bytes());
            b[40..48].copy_from_slice(&at.to_le_bytes());
            b[48..52].copy_from_slice(&1u32.to_le_bytes());
            b[52..56].copy_from_slice(&(footer_at + i as u32 * 32).to_le_bytes());
            let start64 = if p.pregap_in_data { previous_end } else { previous_end + p.pregap as i64 };
            b[56..64].copy_from_slice(&start64.to_le_bytes());
            d.extend(b);
            let length = sectors as u32 - if p.pregap_in_data { p.pregap } else { 0 };
            extras.extend(p.pregap.to_le_bytes());
            extras.extend(length.to_le_bytes());
            previous_end += (p.pregap + length) as i64;
            let _ = table;
        }
        d.extend(extras);
        for (i, _) in pistes.iter().enumerate() {
            let (_, table, sectors) = blocks[i];
            let mut f = vec![0u8; 32];
            f[0..4].copy_from_slice(&(if mdf.is_some() { name_at } else { 0 }).to_le_bytes());
            f[4] = (group > 0) as u8;
            f[12..16].copy_from_slice(&group.to_le_bytes());
            f[16..24].copy_from_slice(&sectors.to_le_bytes());
            f[24..32].copy_from_slice(&table.to_le_bytes());
            d.extend(f);
        }
        if let Some(name) = mdf {
            d.extend(name.encode_utf16().chain([0]).flat_map(|c| c.to_le_bytes()));
        }
        if let Some(pw) = encrypt {
            let at = d.len() as u32;
            d[88..92].copy_from_slice(&at.to_le_bytes());
            d.extend(header(77, &data_key, 0, 0, (!pw.is_empty()).then_some(pw), false));
        }
        // Compressée, complétée à 16 octets, chiffrée par morceaux de 512 octets.
        let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(&d[18..]).unwrap();
        let mut z = e.finish().unwrap();
        let packed = z.len() as u32;
        z.resize(z.len().div_ceil(16) * 16, 0);
        for part in z.chunks_mut(512) {
            cbc_encrypt(&desc_key[32..64], &desc_key[0..16], part);
        }
        let main = header(11, &desc_key, packed, (d.len() - 18) as u32, None, true);
        let mut head = vec![0u8; 48];
        head[0..16].copy_from_slice(SIGN);
        head[16] = 2;
        head[17] = 1;
        head[18..44].copy_from_slice(b"(C) 2000-2015 Disc Soft Lt");
        if mdf.is_some() {
            head[44..48].copy_from_slice(&((48 + z.len()) as u32).to_le_bytes());
            let mut mds = head;
            mds.extend(z);
            mds.extend(main);
            (mds, body)
        } else {
            head[44..48].copy_from_slice(&u32::MAX.to_le_bytes());
            let footer = 64 + body.len() as u64;
            head.extend(footer.to_le_bytes());
            head.extend(((z.len() + SALT) as u64).to_le_bytes());
            let mut out = head;
            out.extend(body);
            out.extend(z);
            out.extend(main);
            (out, Vec::new())
        }
    }

    #[test]
    fn gf128_and_lrw() {
        // x^127 × x = x^7 + x^2 + x + 1.
        assert_eq!(mulx(1 << 127), 0x87);
        // Le mélange d'un numéro est la somme de ceux de ses bits ; les pas suivent les numéros.
        let key: Vec<u8> = (0..64u8).collect();
        let l = Lrw::new(&key);
        let mut t = l.tweak(5);
        for n in 5u64..300 {
            assert_eq!(t, l.tweak(n));
            t ^= l.step[n.trailing_ones() as usize];
        }
        let mut data: Vec<u8> = (0..4000u32).map(|i| (i * 31) as u8).collect();
        let orig = data.clone();
        lrw_encrypt(&key, &mut data, 9);
        assert_ne!(data, orig);
        l.decrypt(&mut data, 9);
        assert_eq!(data, orig);
    }
}
