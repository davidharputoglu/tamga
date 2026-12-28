//! ECM (Error Code Modeler, de Neill Corlett) : une image de CD dont les codes de correction des
//! secteurs (EDC/ECC) ont été enlevés pour qu'elle prenne moins de place. Ils sont recalculés à la
//! lecture (norme ECMA-130), à la demande : un index des blocs permet de lire n'importe où.

use super::{Packed, Source};
use anyhow::{anyhow, bail, Result};
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Tables de calcul des codes : EDC (CRC 32 bits du CD) et ECC (Reed-Solomon, corps de Galois 2⁸).
struct Tables {
    edc: [u32; 256],
    ecc_f: [u8; 256],
    ecc_b: [u8; 256],
}

fn tables() -> &'static Tables {
    static T: std::sync::OnceLock<Tables> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let mut t = Tables { edc: [0; 256], ecc_f: [0; 256], ecc_b: [0; 256] };
        for i in 0..256u32 {
            let j = (i << 1) ^ if i & 0x80 != 0 { 0x11D } else { 0 };
            t.ecc_f[i as usize] = j as u8;
            t.ecc_b[(i ^ j) as usize & 0xFF] = i as u8;
            let mut e = i;
            for _ in 0..8 {
                e = (e >> 1) ^ if e & 1 != 0 { 0xD801_8001 } else { 0 };
            }
            t.edc[i as usize] = e;
        }
        t
    })
}

/// Code de détection d'erreur (EDC) d'un morceau de secteur.
pub fn edc(data: &[u8]) -> u32 {
    let t = tables();
    data.iter().fold(0u32, |e, &b| (e >> 8) ^ t.edc[((e ^ b as u32) & 0xFF) as usize])
}

/// Une moitié du code de correction (P ou Q), calculée sur l'en-tête et les données (octets 12 à 2075).
fn ecc_block(sector: &mut [u8], major_count: usize, minor_count: usize, major_mult: usize, minor_inc: usize, dest: usize) {
    let t = tables();
    let size = major_count * minor_count;
    for major in 0..major_count {
        let mut index = (major >> 1) * major_mult + (major & 1);
        let (mut a, mut b) = (0u8, 0u8);
        for _ in 0..minor_count {
            let v = sector[12 + index];
            index += minor_inc;
            if index >= size {
                index -= size;
            }
            a ^= v;
            b ^= v;
            a = t.ecc_f[a as usize];
        }
        a = t.ecc_b[(t.ecc_f[a as usize] ^ b) as usize];
        sector[dest + major] = a;
        sector[dest + major + major_count] = a ^ b;
    }
}

/// Code de correction complet (P puis Q) d'un secteur de 2352 octets.
pub fn ecc(sector: &mut [u8]) {
    ecc_block(sector, 86, 24, 2, 86, 0x81C);
    ecc_block(sector, 52, 43, 86, 88, 0x8C8);
}

/// Secteur mode 1 complet à partir de son adresse (3 octets) et de ses 2048 octets de données.
pub fn mode1_sector(address: &[u8], data: &[u8]) -> [u8; 2352] {
    let mut s = [0u8; 2352];
    s[1..11].fill(0xFF);
    s[12..15].copy_from_slice(address);
    s[15] = 1;
    s[16..2064].copy_from_slice(data);
    let e = edc(&s[0..0x810]);
    s[0x810..0x814].copy_from_slice(&e.to_le_bytes());
    ecc(&mut s);
    s
}

/// Secteur mode 2 forme 1 sans synchro ni en-tête (2336 octets) à partir du sous-en-tête et des données.
fn mode2_form1(sub: &[u8], data: &[u8]) -> [u8; 2336] {
    let mut s = [0u8; 2352];
    s[0x10..0x14].copy_from_slice(sub);
    s[0x14..0x18].copy_from_slice(sub);
    s[0x18..0x818].copy_from_slice(data);
    let e = edc(&s[0x10..0x818]);
    s[0x818..0x81C].copy_from_slice(&e.to_le_bytes());
    // L'adresse ne compte pas dans le code de correction du mode 2 : elle reste à zéro ici.
    ecc(&mut s);
    s[0x10..0x930].try_into().unwrap()
}

/// Secteur mode 2 forme 2 sans synchro ni en-tête (2336 octets).
fn mode2_form2(sub: &[u8], data: &[u8]) -> [u8; 2336] {
    let mut s = [0u8; 2336];
    s[0..4].copy_from_slice(sub);
    s[4..8].copy_from_slice(sub);
    s[8..2332].copy_from_slice(data);
    let e = edc(&s[0..2332]);
    s[2332..2336].copy_from_slice(&e.to_le_bytes());
    s
}

/// Un bloc du fichier .ecm : `count` éléments du même genre.
#[derive(Clone, Copy, Debug)]
struct Block {
    kind: u8,
    count: u64,
    /// Position dans le fichier .ecm.
    input: u64,
    /// Position dans l'image décodée.
    output: u64,
}

impl Block {
    /// Octets lus et rendus par élément.
    fn sizes(&self) -> (u64, u64) {
        match self.kind {
            0 => (1, 1),
            1 => (2051, 2352),
            2 => (2052, 2336),
            _ => (2328, 2336),
        }
    }
}

pub struct EcmSource {
    path: PathBuf,
    blocks: Vec<Block>,
    len: u64,
    /// Dernier élément décodé (bloc, élément, octets) : la lecture se fait souvent à la suite.
    cache: Mutex<(usize, u64, Vec<u8>, Option<BufReader<File>>)>,
}

/// Ouvre un fichier .ecm : lit la liste de ses blocs (rapide, sans rien décoder).
pub fn open(path: &Path) -> Result<Packed> {
    let f = File::open(path).map_err(|_| anyhow!("err.discimg_missing: {}", path.display()))?;
    let total = f.metadata()?.len();
    let mut r = BufReader::new(f);
    let mut magic = [0u8; 4];
    r.read_exact(&mut magic).map_err(|_| anyhow!("err.discimg_unknown"))?;
    if &magic != b"ECM\0" {
        bail!("err.discimg_unknown");
    }
    let mut pos = 4u64;
    let mut out = 0u64;
    let mut blocks = Vec::new();
    loop {
        let mut b = [0u8; 1];
        r.read_exact(&mut b).map_err(|_| anyhow!("err.discimg_cut: {}", path.display()))?;
        pos += 1;
        let kind = b[0] & 3;
        let mut num = ((b[0] >> 2) & 0x1F) as u64;
        let mut bits = 5;
        let mut c = b[0];
        while c & 0x80 != 0 {
            r.read_exact(&mut b).map_err(|_| anyhow!("err.discimg_cut: {}", path.display()))?;
            pos += 1;
            c = b[0];
            if bits > 31 {
                bail!("err.discimg_damaged");
            }
            num |= ((c & 0x7F) as u64) << bits;
            bits += 7;
        }
        if num == 0xFFFF_FFFF {
            break;
        }
        let block = Block { kind, count: num + 1, input: pos, output: out };
        let (i, o) = block.sizes();
        pos += i * block.count;
        out += o * block.count;
        if pos > total {
            bail!("err.discimg_cut: {}", path.display());
        }
        r.seek(SeekFrom::Start(pos))?;
        blocks.push(block);
    }
    Ok(Packed::new(EcmSource { path: path.to_path_buf(), blocks, len: out, cache: Mutex::new((usize::MAX, 0, Vec::new(), None)) }))
}

impl Source for EcmSource {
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
        let bi = self.blocks.partition_point(|b| b.output <= pos) - 1;
        let b = self.blocks[bi];
        let (isz, osz) = b.sizes();
        let mut guard = self.cache.lock().unwrap();
        let (cb, ce, data, file) = &mut *guard;
        if file.is_none() {
            *file = Some(BufReader::new(File::open(&self.path)?));
        }
        let f = file.as_mut().unwrap();
        if b.kind == 0 {
            // Octets gardés tels quels.
            let at = pos - b.output;
            let n = (b.count - at).min(buf.len() as u64) as usize;
            f.seek(SeekFrom::Start(b.input + at))?;
            f.read_exact(&mut buf[..n])?;
            return Ok(n);
        }
        let el = (pos - b.output) / osz;
        if *cb != bi || *ce != el || data.is_empty() {
            let mut raw = vec![0u8; isz as usize];
            f.seek(SeekFrom::Start(b.input + el * isz))?;
            f.read_exact(&mut raw)?;
            *data = match b.kind {
                1 => mode1_sector(&raw[0..3], &raw[3..2051]).to_vec(),
                2 => mode2_form1(&raw[0..4], &raw[4..2052]).to_vec(),
                _ => mode2_form2(&raw[0..4], &raw[4..2328]).to_vec(),
            };
            *cb = bi;
            *ce = el;
        }
        let at = ((pos - b.output) % osz) as usize;
        let n = (osz as usize - at).min(buf.len());
        buf[..n].copy_from_slice(&data[at..at + n]);
        Ok(n)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Code un .bin en .ecm (pour les essais) : mode 1 complet → genre 1, le reste tel quel.
    pub fn encode(bin: &[u8]) -> Vec<u8> {
        let mut out = b"ECM\0".to_vec();
        let mut put = |out: &mut Vec<u8>, kind: u8, count: u64| {
            let n = count - 1;
            let mut c = (kind & 3) | (((n & 0x1F) as u8) << 2);
            let mut rest = n >> 5;
            if rest > 0 {
                c |= 0x80;
            }
            out.push(c);
            while rest > 0 {
                let mut d = (rest & 0x7F) as u8;
                rest >>= 7;
                if rest > 0 {
                    d |= 0x80;
                }
                out.push(d);
            }
        };
        let mut i = 0;
        let mut literal = Vec::new();
        let flush = |out: &mut Vec<u8>, lit: &mut Vec<u8>, put: &mut dyn FnMut(&mut Vec<u8>, u8, u64)| {
            if !lit.is_empty() {
                put(out, 0, lit.len() as u64);
                out.extend(lit.drain(..));
            }
        };
        while i + 2352 <= bin.len() {
            let s = &bin[i..i + 2352];
            if s[15] == 1 && mode1_sector(&s[12..15], &s[16..2064])[..] == s[..] {
                flush(&mut out, &mut literal, &mut put);
                put(&mut out, 1, 1);
                out.extend(&s[12..15]);
                out.extend(&s[16..2064]);
            } else {
                literal.extend(s);
            }
            i += 2352;
        }
        literal.extend(&bin[i..]);
        flush(&mut out, &mut literal, &mut put);
        // Fin : 0xFFFFFFFF, puis l'EDC de tout (pas vérifié par TAMGA).
        out.extend([0xFC, 0xFF, 0xFF, 0xFF, 0x3F]);
        out.extend(edc(bin).to_le_bytes());
        out
    }

    #[test]
    fn codes_and_decoding() {
        // Un secteur mode 1 refait doit être identique : synchro, EDC et ECC compris.
        let data: Vec<u8> = (0..2048u32).map(|i| (i * 7 % 251) as u8).collect();
        let s = mode1_sector(&[0x00, 0x02, 0x10], &data);
        assert_eq!(&s[0..12], &[0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0]);
        assert_eq!(edc(&s[0..0x810]).to_le_bytes(), s[0x810..0x814]);
        // Un secteur abîmé ne redonne pas le même code.
        let mut bad = s;
        bad[100] ^= 1;
        let mut again = bad;
        ecc(&mut again);
        assert_ne!(again[0x81C..], s[0x81C..]);
        // Mode 2 : l'EDC de la forme 2 couvre sous-en-tête et données.
        let f2 = mode2_form2(&[1, 2, 0x20, 4], &vec![9u8; 2324]);
        assert_eq!(edc(&f2[0..2332]).to_le_bytes(), f2[2332..2336]);
        let f1 = mode2_form1(&[1, 2, 0, 4], &data);
        assert_eq!(&f1[8..2056], &data[..]);
    }
}
