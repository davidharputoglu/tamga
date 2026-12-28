//! UIF (MagicISO) : une image compressée par blocs (zlib), décrite à la fin du fichier (« bbis ») ;
//! parfois protégée par un mot de passe (DES). Les disques de musique ou mixtes contiennent en plus la
//! liste des pistes (« blms »). Le format a été décrit par le programme libre uif2iso (Luigi Auriemma).

use super::{Data, Layout, Packed, Source};
use anyhow::{anyhow, bail, Result};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const BBIS: &[u8; 4] = b"bbis";
const BLHR: &[u8; 4] = b"blhr";
const BSDR: &[u8; 4] = b"bsdr";
const BLMS: &[u8; 4] = b"blms";
const BLSS: &[u8; 4] = b"blss";
/// Dans la description de fin (64 octets, champs alignés sur 2 octets) : où est la liste des blocs.
const BLHR_AT: usize = 28;

fn le16(b: &[u8], at: usize) -> u64 {
    u16::from_le_bytes([b[at], b[at + 1]]) as u64
}
fn le32(b: &[u8], at: usize) -> u64 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as u64
}
fn le64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// Clé DES tirée du mot de passe : les 32 premiers octets lus comme 4 nombres de 64 bits, additionnés.
fn key(password: &str) -> [u8; 8] {
    let mut k = [0u8; 32];
    let b = password.as_bytes();
    k[..b.len().min(32)].copy_from_slice(&b[..b.len().min(32)]);
    let sum = (0..4).map(|i| u64::from_le_bytes(k[i * 8..i * 8 + 8].try_into().unwrap())).fold(0u64, |a, v| a.wrapping_add(v));
    sum.to_le_bytes()
}

struct Des(des::Des);

impl Des {
    /// Déchiffre les blocs entiers de 8 octets (le reste est laissé tel quel).
    fn decrypt(&self, data: &mut [u8]) {
        use des::cipher::{generic_array::GenericArray, BlockDecrypt};
        let n = data.len() & !7;
        for b in data[..n].chunks_exact_mut(8) {
            self.0.decrypt_block(GenericArray::from_mut_slice(b));
        }
    }
}

/// Un bloc de l'image : où il est, où il va, comment il est rangé (1 tel quel, 3 zéros, 5 zlib).
#[derive(Clone, Copy, Debug)]
struct Block {
    offset: u64,
    zsize: u64,
    sector: u64,
    sectors: u64,
    kind: u32,
}

pub struct UifSource {
    path: PathBuf,
    blocks: Vec<Block>,
    sector_size: u64,
    len: u64,
    des: Option<Des>,
    cache: Mutex<(usize, Vec<u8>)>,
}

/// Lit une partie compressée de l'en-tête (zlib), déchiffrée si besoin.
fn unzip(f: &mut File, len: u64, des: &Option<Des>, out_len: usize) -> Result<Vec<u8>> {
    let mut raw = vec![0u8; len as usize];
    f.read_exact(&mut raw).map_err(|_| anyhow!("err.discimg_damaged"))?;
    if let Some(d) = des {
        d.decrypt(&mut raw);
    }
    let mut out = vec![0u8; out_len];
    let mut z = flate2::read::ZlibDecoder::new(&raw[..]);
    z.read_exact(&mut out).map_err(|_| anyhow!(if des.is_some() { "err.discimg_bad_password" } else { "err.discimg_damaged" }))?;
    Ok(out)
}

/// L'image UIF est-elle protégée par un mot de passe ?
pub fn needs_password(path: &Path) -> bool {
    (|| -> Option<bool> {
        let mut f = File::open(path).ok()?;
        let len = f.metadata().ok()?.len();
        let mut b = [0u8; 64];
        f.seek(SeekFrom::Start(len.checked_sub(64)?)).ok()?;
        f.read_exact(&mut b).ok()?;
        let mut h = [0u8; 4];
        f.seek(SeekFrom::Start(le64(&b, BLHR_AT))).ok()?;
        f.read_exact(&mut h).ok()?;
        Some(&h == BSDR)
    })()
    .unwrap_or(false)
}

pub fn parse(path: &Path, password: Option<&str>) -> Result<Layout> {
    let mut f = File::open(path).map_err(|_| anyhow!("err.discimg_missing: {}", path.display()))?;
    let len = f.metadata()?.len();
    if len < 64 {
        bail!("err.discimg_unknown");
    }
    let mut bbis = [0u8; 64];
    f.seek(SeekFrom::Start(len - 64))?;
    f.read_exact(&mut bbis)?;
    if &bbis[0..4] != BBIS {
        bail!("err.discimg_unknown");
    }
    let mut des = None;
    let mut blhr_at = le64(&bbis, BLHR_AT);
    f.seek(SeekFrom::Start(blhr_at))?;
    let mut h = [0u8; 16];
    f.read_exact(&mut h).map_err(|_| anyhow!("err.discimg_damaged"))?;
    if &h[0..4] == BSDR {
        // Protégée : la vraie description suit, chiffrée.
        let Some(pw) = password.filter(|p| !p.is_empty()) else { bail!("err.discimg_password") };
        use des::cipher::KeyInit;
        let d = Des(des::Des::new_from_slice(&key(pw)).map_err(|_| anyhow!("err.discimg_bad_password"))?);
        let hash: [u8; 16] = bbis[40..56].try_into().unwrap();
        // « bsdr », sa taille (64), puis la description chiffrée.
        f.seek(SeekFrom::Start(blhr_at + 8))?;
        f.read_exact(&mut bbis).map_err(|_| anyhow!("err.discimg_damaged"))?;
        d.decrypt(&mut bbis);
        bbis[40..56].copy_from_slice(&hash);
        if &bbis[0..4] != BBIS {
            bail!("err.discimg_bad_password");
        }
        blhr_at = le64(&bbis, BLHR_AT) + 64 + 8;
        f.seek(SeekFrom::Start(blhr_at))?;
        f.read_exact(&mut h).map_err(|_| anyhow!("err.discimg_damaged"))?;
        des = Some(d);
    }
    if &h[0..4] != BLHR {
        bail!(if des.is_some() { "err.discimg_bad_password" } else { "err.discimg_damaged" });
    }
    let image_type = le16(&bbis, 10);
    let sectors = le32(&bbis, 16);
    let sector_size = le32(&bbis, 20);
    let num = le32(&h, 12) as usize;
    let list = unzip(&mut f, le32(&h, 4).saturating_sub(8), &des, num * 24)?;
    let blocks: Vec<Block> = list
        .chunks_exact(24)
        .map(|b| Block { offset: le64(b, 0), zsize: le32(b, 8), sector: le32(b, 12), sectors: le32(b, 16), kind: le32(b, 20) as u32 })
        .collect();
    if sector_size == 0 || blocks.iter().any(|b| !matches!(b.kind, 1 | 3 | 5)) {
        bail!("err.discimg_unsupported: UIF");
    }
    // Disque mixte : la liste des pistes (« blms ») et, si elle existe, celle du .cue (« blss »).
    let mut blms = None;
    let mut cue_kind = false;
    if image_type == 9 {
        let mut mh = [0u8; 16];
        if f.read_exact(&mut mh).is_ok() && &mh[0..4] == BLMS {
            let data = unzip(&mut f, le32(&mh, 4).saturating_sub(8), &des, le32(&mh, 12) as usize)?;
            let mut sh = [0u8; 16];
            if f.read_exact(&mut sh).is_ok() && &sh[0..4] == BLSS {
                cue_kind = le32(&sh, 12) > 0;
            }
            blms = Some(data);
        }
    }
    let end = blocks.iter().map(|b| (b.sector + b.sectors) * sector_size).max().unwrap_or(0);
    let total = (sectors * sector_size).max(end);
    let src = UifSource { path: path.to_path_buf(), blocks, sector_size, len: total, des, cache: Mutex::new((usize::MAX, Vec::new())) };
    if image_type == 9 && !cue_kind {
        let mut l = super::parse_nrg_data(&nero_end(src, sector_size)?)?;
        l.format = "uif";
        return Ok(l);
    }
    let data = Data::Packed(Packed::new(src));
    match (image_type, blms) {
        (8, _) => super::single_track("uif", data),
        (9, Some(b)) if cue_kind => {
            // Pistes décrites comme dans un .cue (les 2 secondes du début sont retirées des positions).
            let text = cue_from_blms(&b).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
            let mut l = super::parse_cue_text(&text, path.parent().unwrap_or(Path::new(".")), path, Some(data))?;
            l.format = "uif";
            Ok(l)
        }
        // Les autres disques mixtes contiennent une image Nero, suivie de zéros jusqu'au bout du dernier secteur.
        (9, _) => bail!("err.discimg_damaged"),
        _ => bail!("err.discimg_unsupported: UIF {image_type}"),
    }
}

/// Fin de l'image Nero contenue : la marque « NER5 » ou « NERO » dans les deux derniers secteurs.
fn nero_end(mut src: UifSource, sector_size: u64) -> Result<Data> {
    let span = (2 * sector_size).min(src.len);
    let mut tail = vec![0u8; span as usize];
    let at = src.len - span;
    let mut got = 0;
    while got < tail.len() {
        let n = src.read_at(at + got as u64, &mut tail[got..])?;
        if n == 0 {
            break;
        }
        got += n;
    }
    let end = (0..tail.len().saturating_sub(11))
        .rev()
        .find_map(|i| match &tail[i..i + 4] {
            b"NER5" => Some(i + 12),
            b"NERO" => Some(i + 8),
            _ => None,
        })
        .ok_or_else(|| anyhow!("err.discimg_damaged"))?;
    src.len = at + end as u64;
    Ok(Data::Packed(Packed::new(src)))
}

/// Texte .cue des pistes d'un disque mixte (entrées de 68 octets).
fn cue_from_blms(b: &[u8]) -> Option<String> {
    if b.len() < 0x40 {
        return None;
    }
    let bin = le32(b, 4) as usize;
    let cue = le32(b, 0x10) as usize;
    let mut p = 0x40;
    for at in [bin, cue] {
        if at != 0 && at < b.len() {
            p = at + b[at..].iter().position(|&c| c == 0)? + 1;
        }
    }
    let mut text = String::from("FILE \"image.bin\" BINARY\n");
    while p + 68 <= b.len() {
        let e = &b[p..p + 68];
        p += 68;
        if e[3] & 0xA0 != 0 {
            continue;
        }
        let size = le32(e, 24);
        let ss = e[9].checked_sub(2)?;
        let kind = if matches!(e[1], 0x10 | 0x12) { "AUDIO".to_string() } else { format!("MODE{}/{size}", e[11]) };
        text += &format!("  TRACK {:02} {kind}\n    INDEX 01 {:02}:{:02}:{:02}\n", e[3], e[8], ss, e[10]);
    }
    Some(text)
}

impl UifSource {
    fn block(&self, i: usize) -> Result<Vec<u8>> {
        let b = self.blocks[i];
        let out_len = (b.sectors * self.sector_size) as usize;
        let mut out = vec![0u8; out_len];
        if b.kind == 3 || b.zsize == 0 {
            return Ok(out);
        }
        let mut f = File::open(&self.path)?;
        f.seek(SeekFrom::Start(b.offset))?;
        let mut raw = vec![0u8; b.zsize as usize];
        f.read_exact(&mut raw).map_err(|_| anyhow!("err.discimg_cut: {}", self.path.display()))?;
        if let Some(d) = &self.des {
            d.decrypt(&mut raw);
        }
        if b.kind == 1 {
            let n = raw.len().min(out_len);
            out[..n].copy_from_slice(&raw[..n]);
        } else {
            let mut z = flate2::read::ZlibDecoder::new(&raw[..]);
            z.read_exact(&mut out).map_err(|_| anyhow!("err.discimg_damaged"))?;
        }
        Ok(out)
    }
}

impl Source for UifSource {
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
        let s = pos / self.sector_size;
        let Some(i) = self.blocks.iter().position(|b| s >= b.sector && s < b.sector + b.sectors) else {
            // Entre deux blocs : des zéros jusqu'au bloc suivant.
            let next = self.blocks.iter().map(|b| b.sector * self.sector_size).filter(|&p| p > pos).min().unwrap_or(self.len);
            let n = ((next - pos) as usize).min(buf.len());
            buf[..n].fill(0);
            return Ok(n);
        };
        let mut g = self.cache.lock().unwrap();
        if g.0 != i {
            g.1 = self.block(i)?;
            g.0 = i;
        }
        let at = (pos - self.blocks[i].sector * self.sector_size) as usize;
        let n = (g.1.len() - at).min(buf.len());
        buf[..n].copy_from_slice(&g.1[at..at + n]);
        Ok(n)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    fn z(data: &[u8]) -> Vec<u8> {
        let mut e = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(data).unwrap();
        e.finish().unwrap()
    }

    /// Une image UIF d'essai (ISO) : blocs zlib de 16 secteurs, un bloc de zéros ; chiffrée si `password`.
    pub fn make(iso: &[u8], password: Option<&str>) -> Vec<u8> {
        use des::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
        let enc = password.map(|p| des::Des::new_from_slice(&key(p)).unwrap());
        let crypt = |d: &mut Vec<u8>| {
            if let Some(c) = &enc {
                let n = d.len() & !7;
                for b in d[..n].chunks_exact_mut(8) {
                    c.encrypt_block(GenericArray::from_mut_slice(b));
                }
            }
        };
        let mut out = Vec::new();
        let mut list = Vec::new();
        for (i, part) in iso.chunks(16 * 2048).enumerate() {
            let sector = (i * 16) as u32;
            let sectors = (part.len() / 2048) as u32;
            let (kind, mut data) = if part.iter().all(|&b| b == 0) { (3u32, Vec::new()) } else { (5, z(part)) };
            crypt(&mut data);
            list.extend((out.len() as u64).to_le_bytes());
            list.extend((data.len() as u32).to_le_bytes());
            list.extend(sector.to_le_bytes());
            list.extend(sectors.to_le_bytes());
            list.extend(kind.to_le_bytes());
            out.extend(data);
        }
        let num = (list.len() / 24) as u32;
        let mut zl = z(&list);
        crypt(&mut zl);
        let mut bbis = vec![0u8; 64];
        bbis[0..4].copy_from_slice(BBIS);
        bbis[8..10].copy_from_slice(&1u16.to_le_bytes());
        bbis[10..12].copy_from_slice(&8u16.to_le_bytes());
        bbis[16..20].copy_from_slice(&((iso.len() / 2048) as u32).to_le_bytes());
        bbis[20..24].copy_from_slice(&2048u32.to_le_bytes());
        if password.is_some() {
            // bsdr, puis la vraie description chiffrée ; la description visible renvoie au bsdr.
            let bsdr_at = out.len() as u64;
            let mut real = bbis.clone();
            real[28..36].copy_from_slice(&bsdr_at.to_le_bytes());
            crypt(&mut real);
            out.extend(BSDR);
            out.extend(64u32.to_le_bytes());
            out.extend(&real);
            out.extend(BLHR);
            out.extend(((zl.len() + 8) as u32).to_le_bytes());
            out.extend(1u32.to_le_bytes());
            out.extend(num.to_le_bytes());
            out.extend(&zl);
            bbis[28..36].copy_from_slice(&bsdr_at.to_le_bytes());
        } else {
            bbis[28..36].copy_from_slice(&(out.len() as u64).to_le_bytes());
            out.extend(BLHR);
            out.extend(((zl.len() + 8) as u32).to_le_bytes());
            out.extend(1u32.to_le_bytes());
            out.extend(num.to_le_bytes());
            out.extend(&zl);
        }
        out.extend(bbis);
        out
    }
}
