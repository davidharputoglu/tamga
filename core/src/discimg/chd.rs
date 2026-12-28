//! CHD (MAME, aussi utilisé par les émulateurs) : une image de CD compressée par blocs. Les pistes sont
//! décrites par des lignes « TRACK:1 TYPE:MODE1_RAW SUBTYPE:NONE FRAMES:… PREGAP:… PGTYPE:… POSTGAP:… ».
//! Chaque secteur prend 2448 octets (secteur + 96 octets de sous-canal) ; les pistes sont complétées
//! à un multiple de 4 secteurs ; la musique est rangée octet fort d'abord.

use super::{Mode, Packed, Seg, Source, Track};
use anyhow::{anyhow, bail, Result};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Mutex;

const FRAME: u64 = 2448;

struct Inner {
    chd: chd::Chd<BufReader<File>>,
    cmp: Vec<u8>,
    hunk: Vec<u8>,
    cached: Option<u32>,
}

pub struct ChdSource {
    name: String,
    len: u64,
    hunk_size: u64,
    inner: Mutex<Inner>,
}

impl Source for ChdSource {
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
        let n = (pos / self.hunk_size) as u32;
        let mut g = self.inner.lock().unwrap();
        let g = &mut *g;
        if g.cached != Some(n) {
            g.cached = None;
            let mut h = g.chd.hunk(n).map_err(|e| anyhow!("err.discimg_damaged: {e}"))?;
            h.read_hunk_in(&mut g.cmp, &mut g.hunk).map_err(|e| anyhow!("err.discimg_damaged: {e}"))?;
            g.cached = Some(n);
        }
        let at = (pos % self.hunk_size) as usize;
        let k = (g.hunk.len() - at).min(buf.len()).min((self.len - pos) as usize);
        buf[..k].copy_from_slice(&g.hunk[at..at + k]);
        Ok(k)
    }
}

/// Valeur d'un champ « NOM:valeur » d'une ligne de piste.
fn field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    line.split_whitespace().find_map(|w| w.strip_prefix(name).and_then(|v| v.strip_prefix(':')))
}

pub fn parse(path: &Path) -> Result<super::Layout> {
    let f = File::open(path).map_err(|_| anyhow!("err.discimg_missing: {}", path.display()))?;
    let mut chd = chd::Chd::open(BufReader::new(f), None).map_err(|e| match e {
        chd::Error::RequiresParent => anyhow!("err.discimg_unsupported: CHD parent"),
        _ => anyhow!("err.discimg_unknown"),
    })?;
    if chd.header().has_parent() {
        bail!("err.discimg_unsupported: CHD parent");
    }
    if chd.header().unit_bytes() as u64 != FRAME {
        // DVD ou disque dur : pas un CD.
        bail!("err.discimg_unsupported: CHD {}", chd.header().unit_bytes());
    }
    let metas: Vec<chd::metadata::Metadata> = chd.metadata_refs().try_into().map_err(|_| anyhow!("err.discimg_damaged"))?;
    let cht2 = chd::metadata::KnownMetadata::CdRomTrack2 as u32;
    let chtr = chd::metadata::KnownMetadata::CdRomTrack as u32;
    let mut lines: Vec<String> = metas
        .iter()
        .filter(|m| m.metatag == cht2 || m.metatag == chtr)
        .map(|m| String::from_utf8_lossy(&m.value).trim_end_matches('\0').to_string())
        .collect();
    if lines.is_empty() {
        bail!("err.discimg_unsupported: CHD (GD-ROM ?)");
    }
    lines.sort_by_key(|l| field(l, "TRACK").and_then(|n| n.parse::<u32>().ok()).unwrap_or(0));
    let hunk_size = chd.header().hunk_size() as u64;
    let len = chd.header().logical_bytes();
    let hunk = chd.get_hunksized_buffer();
    let src = Packed::new(ChdSource { name: path.display().to_string(), len, hunk_size, inner: Mutex::new(Inner { chd, cmp: Vec::new(), hunk, cached: None }) });
    let mut tracks = Vec::new();
    let mut frame = 0u64;
    for l in &lines {
        let number: u32 = field(l, "TRACK").and_then(|n| n.parse().ok()).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
        let ty = field(l, "TYPE").unwrap_or("");
        let frames: u64 = field(l, "FRAMES").and_then(|n| n.parse().ok()).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
        let pregap: u64 = field(l, "PREGAP").and_then(|n| n.parse().ok()).unwrap_or(0);
        let pgtype = field(l, "PGTYPE").unwrap_or("");
        let postgap: u64 = field(l, "POSTGAP").and_then(|n| n.parse().ok()).unwrap_or(0);
        let mode = match ty {
            "AUDIO" => Mode::Audio,
            "MODE1" => Mode::Mode1,
            "MODE1_RAW" => Mode::Mode1Raw,
            "MODE2" | "MODE2_FORM_MIX" => Mode::Mode2,
            "MODE2_FORM1" => Mode::Mode2Form1,
            "MODE2_FORM2" => Mode::Mode2Form2,
            "MODE2_RAW" => Mode::Mode2Raw,
            _ => bail!("err.discimg_unsupported: CHD {ty}"),
        };
        // Chaque secteur occupe 2448 octets : les données au début, le reste est sauté.
        let mut t = Track::new(number, 1, mode, FRAME - mode.size());
        t.segs.push(Seg::Packed { src: src.clone(), offset: frame * FRAME, bytes: frames * FRAME, big_endian: mode.is_audio() });
        // Prégap dans l'image (« V… ») ou ajouté vide.
        if pregap > 0 {
            if pgtype.starts_with('V') {
                t.pregap = pregap.min(frames);
            } else {
                t.zero_pregap = pregap;
            }
        }
        if tracks.is_empty() && !pgtype.starts_with('V') {
            // Les 2 secondes du début du disque ne sont pas un prégap à ajouter.
            t.zero_pregap = t.zero_pregap.saturating_sub(150);
        }
        t.postgap = postgap;
        frame += frames.div_ceil(4) * 4;
        tracks.push(t);
    }
    if frame * FRAME > len + hunk_size {
        bail!("err.discimg_damaged");
    }
    Ok(super::Layout { format: "chd", tracks, catalog: None })
}
