//! Images de disque faites par d'autres programmes : CUE/BIN (CDRWIN, ImgBurn…), NRG (Nero),
//! CCD/IMG/SUB (CloneCD), TOC (cdrdao). TAMGA les lit pour les graver, ou pour les convertir en .iso
//! (disque de fichiers), ou en .bin + .cue (disque avec de la musique).
//!
//! Chaque image devient une liste de pistes (`Track`) dont les données sont des morceaux de fichiers
//! (`Seg`). Rien n'est copié pour lire une image : les morceaux sont lus là où ils sont.

use anyhow::{anyhow, bail, Result};

mod b6t;
mod c2d;
mod cdi;
mod chd;
mod cif;
mod cso;
mod daa;
mod ecm;
mod isz;
mod mds;
mod mdx;
mod packed;
mod uif;
use serde::Serialize;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Secteurs d'une seconde de CD.
pub const FRAMES: u64 = 75;

/// Genre de secteur d'une piste.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Mode {
    /// Musique : 2352 octets.
    Audio,
    /// Données mode 1 : 2048 octets.
    Mode1,
    /// Données mode 1 complètes (synchro, en-tête, correction) : 2352 octets.
    Mode1Raw,
    /// Données mode 2 sans forme (avec le sous-en-tête) : 2336 octets.
    Mode2,
    /// Données mode 2 forme 1 : 2048 octets.
    Mode2Form1,
    /// Données mode 2 forme 2 : 2324 octets.
    Mode2Form2,
    /// Données mode 2 complètes : 2352 octets.
    Mode2Raw,
}

impl Mode {
    /// Octets d'un secteur (sans sous-canal).
    pub fn size(self) -> u64 {
        match self {
            Mode::Audio | Mode::Mode1Raw | Mode::Mode2Raw => 2352,
            Mode::Mode1 | Mode::Mode2Form1 => 2048,
            Mode::Mode2 => 2336,
            Mode::Mode2Form2 => 2324,
        }
    }

    pub fn is_audio(self) -> bool {
        self == Mode::Audio
    }

    fn is_mode2(self) -> bool {
        matches!(self, Mode::Mode2 | Mode::Mode2Form1 | Mode::Mode2Form2 | Mode::Mode2Raw)
    }

    fn cue(self) -> &'static str {
        match self {
            Mode::Audio => "AUDIO",
            Mode::Mode1 => "MODE1/2048",
            Mode::Mode1Raw => "MODE1/2352",
            Mode::Mode2 => "MODE2/2336",
            Mode::Mode2Form1 => "MODE2/2048",
            Mode::Mode2Form2 => "MODE2/2324",
            Mode::Mode2Raw => "MODE2/2352",
        }
    }

    fn toc(self) -> &'static str {
        match self {
            Mode::Audio => "AUDIO",
            Mode::Mode1 => "MODE1",
            Mode::Mode1Raw => "MODE1_RAW",
            Mode::Mode2 => "MODE2",
            Mode::Mode2Form1 => "MODE2_FORM1",
            Mode::Mode2Form2 => "MODE2_FORM2",
            Mode::Mode2Raw => "MODE2_RAW",
        }
    }
}

/// Données rangées autrement que telles quelles dans un fichier : compressées (.isz, .chd), codées
/// (.ecm), découpées en plusieurs fichiers (.mdf, .md0…). Lues à la demande, sans tout copier.
pub trait Source: Send + Sync {
    /// Octets une fois décodés.
    fn len(&self) -> u64;
    /// Lit à partir de `pos` ; 0 à la fin.
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> Result<usize>;
    /// Nom pour le journal et les messages.
    fn name(&self) -> String;
}

/// Une source partagée par les pistes qui la lisent.
#[derive(Clone)]
pub struct Packed(pub std::sync::Arc<dyn Source>);

impl std::fmt::Debug for Packed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Packed({})", self.0.name())
    }
}

impl PartialEq for Packed {
    fn eq(&self, o: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &o.0)
    }
}

impl Packed {
    pub fn new(s: impl Source + 'static) -> Self {
        Packed(std::sync::Arc::new(s))
    }
}

/// Un fichier de données d'une image : tel quel, ou dans un conteneur.
#[derive(Clone, Debug)]
pub enum Data {
    File(PathBuf),
    Packed(Packed),
}

impl Data {
    pub fn len(&self) -> Result<u64> {
        Ok(match self {
            Data::File(p) => std::fs::metadata(p).map_err(|_| anyhow!("err.discimg_missing: {}", p.display()))?.len(),
            Data::Packed(s) => s.0.len(),
        })
    }

    pub fn seg(&self, offset: u64, bytes: u64, big_endian: bool) -> Seg {
        match self {
            Data::File(path) => Seg::File { path: path.clone(), offset, bytes, big_endian },
            Data::Packed(src) => Seg::Packed { src: src.clone(), offset, bytes, big_endian },
        }
    }

    /// Lit `buf.len()` octets à `pos` (moins à la fin).
    pub fn read_at(&self, pos: u64, buf: &mut [u8]) -> Result<usize> {
        match self {
            Data::File(p) => {
                let mut f = File::open(p).map_err(|_| anyhow!("err.discimg_missing: {}", p.display()))?;
                f.seek(SeekFrom::Start(pos))?;
                let mut got = 0;
                while got < buf.len() {
                    let n = f.read(&mut buf[got..])?;
                    if n == 0 {
                        break;
                    }
                    got += n;
                }
                Ok(got)
            }
            Data::Packed(s) => read_full(&*s.0, pos, buf),
        }
    }
}

/// Lit jusqu'à remplir `buf` (ou la fin de la source).
fn read_full(s: &dyn Source, pos: u64, buf: &mut [u8]) -> Result<usize> {
    let mut got = 0;
    while got < buf.len() {
        let n = s.read_at(pos + got as u64, &mut buf[got..])?;
        if n == 0 {
            break;
        }
        got += n;
    }
    Ok(got)
}

/// Un morceau des données d'une piste.
#[derive(Clone, Debug, PartialEq)]
pub enum Seg {
    /// `bytes` octets du fichier `path` à partir de `offset`. `big_endian` : musique rangée à l'envers
    /// (octet fort d'abord), remise à l'endroit à la lecture.
    File { path: PathBuf, offset: u64, bytes: u64, big_endian: bool },
    /// Des zéros (silence, ou secteurs vides).
    Zero { bytes: u64 },
    /// `bytes` octets d'une source (image compressée, codée…) à partir de `offset`.
    Packed { src: Packed, offset: u64, bytes: u64, big_endian: bool },
}

impl Seg {
    fn bytes(&self) -> u64 {
        match self {
            Seg::File { bytes, .. } | Seg::Zero { bytes } | Seg::Packed { bytes, .. } => *bytes,
        }
    }
}

/// Une piste du disque.
#[derive(Clone, Debug)]
pub struct Track {
    pub number: u32,
    pub session: u32,
    pub mode: Mode,
    /// Octets de sous-canal après chaque secteur (0 ou 96) : ignorés à la lecture.
    pub sub: u64,
    /// Octets à sauter avant chaque secteur (sous-en-tête gardé à part par certains programmes).
    pub lead: u64,
    /// Données de la piste, à la suite, prégap compris.
    pub segs: Vec<Seg>,
    /// Secteurs de prégap (index 0) au début des données.
    pub pregap: u64,
    /// Secteurs de prégap vides, absents des fichiers (« PREGAP » des fichiers .cue).
    pub zero_pregap: u64,
    /// Secteurs vides ajoutés après la piste (« POSTGAP »).
    pub postgap: u64,
    /// Index 2, 3… : secteurs depuis l'index 1.
    pub indexes: Vec<u64>,
    pub isrc: Option<String>,
    pub copy: bool,
    pub preemph: bool,
    pub four_ch: bool,
}

impl Track {
    fn new(number: u32, session: u32, mode: Mode, sub: u64) -> Self {
        Track { number, session, mode, sub, lead: 0, segs: Vec::new(), pregap: 0, zero_pregap: 0, postgap: 0, indexes: Vec::new(), isrc: None, copy: false, preemph: false, four_ch: false }
    }

    /// Octets d'un secteur dans les fichiers (sous-canal compris).
    pub fn block(&self) -> u64 {
        self.lead + self.mode.size() + self.sub
    }

    /// Les données d'un secteur lu (sans ce qui est avant ni le sous-canal).
    fn main<'a>(&self, block: &'a [u8]) -> &'a [u8] {
        &block[self.lead as usize..(self.lead + self.mode.size()) as usize]
    }

    /// Secteurs des données (prégap présent dans les fichiers compris).
    pub fn sectors(&self) -> u64 {
        let bytes: u64 = self.segs.iter().map(Seg::bytes).sum();
        bytes.div_ceil(self.block())
    }

    /// Secteurs de la piste à partir de l'index 1.
    pub fn length(&self) -> u64 {
        self.sectors().saturating_sub(self.pregap)
    }
}

/// Une image lue.
#[derive(Clone, Debug)]
pub struct Layout {
    /// « cue », « nrg », « ccd » ou « toc ».
    pub format: &'static str,
    pub tracks: Vec<Track>,
    pub catalog: Option<String>,
}

/// Ce que contient une image, pour l'écran et la ligne de commande.
#[derive(Clone, Debug, Serialize)]
pub struct Info {
    /// « iso », « cue », « nrg », « ccd » ou « toc ».
    pub format: String,
    pub tracks: u32,
    pub audio: u32,
    pub data: u32,
    /// Disque de fichiers qui devient un .iso (sinon : .bin + .cue).
    pub iso: bool,
    /// Gravé secteur par secteur, d'un seul coup, sur un CD (musique, Vidéo CD, disque de jeu…).
    pub raw: bool,
    /// Windows sait le graver.
    pub windows: bool,
    /// Plusieurs sessions (pas encore pris en charge).
    pub sessions: u32,
    /// Place sur le disque (octets, à 2048 par secteur).
    pub bytes: u64,
    /// Durée de la musique (secondes).
    pub seconds: u64,
    /// Nom du disque (s'il a des fichiers).
    pub label: String,
    /// Le CD, DVD ou Blu-ray qui suffit.
    pub fits: Option<&'static str>,
}

/// Extensions des images que TAMGA sait lire (sans le point).
pub const EXTENSIONS: &[&str] = &["iso", "cue", "bin", "nrg", "ccd", "img", "toc", "mds", "mdf", "cdi", "chd", "isz", "ecm", "daa", "gbi", "uif", "c2d", "cif", "cso", "b5t", "b6t", "mdx", "gz", "xz"];

/// Extensions des fichiers qui décrivent ou contiennent une image d'un autre programme.
pub fn is_image_ext(ext: &str) -> bool {
    matches!(ext, "cue" | "nrg" | "ccd" | "toc" | "mds" | "cdi" | "chd" | "isz" | "ecm" | "daa" | "gbi" | "uif" | "c2d" | "cif" | "cso" | "b5t" | "b6t" | "mdx")
}

/// « nom.iso.gz », « nom.bin.xz »… : une image compressée d'un seul tenant.
fn is_packed_image(path: &Path) -> bool {
    let ext = ext_of(path);
    (ext == "gz" || ext == "xz") && matches!(ext_of(&path.with_extension("")).as_str(), "iso" | "bin" | "img" | "nrg")
}

/// Le fichier est-il une image d'un autre programme (pas un .iso) ?
pub fn is_other_image(path: &Path) -> bool {
    let ext = ext_of(path);
    if is_image_ext(&ext) || is_packed_image(path) {
        return true;
    }
    // Un .bin, .img ou .mdf seul : son .cue, .ccd ou .mds à côté.
    matches!(ext.as_str(), "bin" | "img" | "mdf") && companion(path).is_some()
}

/// L'image est-elle protégée par un mot de passe (ISZ) ?
pub fn needs_password(path: &Path) -> bool {
    match ext_of(path).as_str() {
        "isz" => isz::needs_password(path).unwrap_or(false),
        "daa" | "gbi" => daa::needs_password(path),
        "uif" => uif::needs_password(path),
        "mdx" => mdx::needs_password(path),
        "mds" => std::fs::read(path).ok().is_some_and(|b| mds::version(&b) == Some(2)) && mdx::needs_password(path),
        _ => false,
    }
}

fn ext_of(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Pour un .bin ou un .img : le .cue, .ccd ou .toc qui le décrit, dans le même dossier.
fn companion(path: &Path) -> Option<PathBuf> {
    let stem = path.file_stem()?.to_string_lossy().to_lowercase();
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase() == stem) && matches!(ext_of(p).as_str(), "cue" | "ccd" | "toc" | "mds"))
        .collect();
    found.sort_by_key(|p| match ext_of(p).as_str() {
        "cue" => 0,
        "ccd" => 1,
        "mds" => 2,
        _ => 3,
    });
    found.into_iter().next()
}

/// Lit une image (le fichier qui la décrit, ou son .bin / .img / .mdf).
pub fn read(path: &Path) -> Result<Layout> {
    read_with(path, None)
}

/// Lit une image ; `password` : pour une image ISZ protégée.
pub fn read_with(path: &Path, password: Option<&str>) -> Result<Layout> {
    if !path.is_file() {
        bail!("err.disc_missing_file: {}", path.display());
    }
    let path = match ext_of(path).as_str() {
        "bin" | "img" | "mdf" => companion(path).ok_or_else(|| anyhow!("err.discimg_unknown"))?,
        _ => path.to_path_buf(),
    };
    let layout = match ext_of(&path).as_str() {
        "cue" => parse_cue(&path)?,
        "nrg" => parse_nrg(&path)?,
        "ccd" => parse_ccd(&path)?,
        "toc" => parse_toc(&path)?,
        "mds" if std::fs::read(&path).ok().is_some_and(|b| mds::version(&b) == Some(2)) => mdx::parse(&path, password)?,
        "mdx" => mdx::parse(&path, password)?,
        "mds" => mds::parse(&path)?,
        "cdi" => cdi::parse(&path)?,
        "chd" => chd::parse(&path)?,
        "isz" => single_track("isz", Data::Packed(isz::open(&path, password)?))?,
        "daa" | "gbi" => single_track(if ext_of(&path) == "gbi" { "gbi" } else { "daa" }, Data::Packed(daa::open(&path, password)?))?,
        "uif" => uif::parse(&path, password)?,
        "c2d" => c2d::parse(&path)?,
        "b5t" | "b6t" => b6t::parse(&path)?,
        "cif" => cif::parse(&path)?,
        "cso" => single_track("cso", Data::Packed(cso::open(&path)?))?,
        "gz" | "xz" if is_packed_image(&path) => {
            // « jeu.bin.gz » avec le .cue de « jeu.bin » : lu par le .cue (comme un .ecm).
            let inner = path.with_extension("");
            if matches!(ext_of(&inner).as_str(), "bin" | "img") {
                if let Some(c) = companion(&inner) {
                    return read_with(&c, password);
                }
            }
            // « nom.nrg.gz » : lu comme un .nrg ; « nom.iso.xz », « nom.bin.gz » : l'image seule.
            let data = Data::Packed(packed::open(&path)?);
            let mut l = match ext_of(&path.with_extension("")).as_str() {
                "nrg" => parse_nrg_data(&data)?,
                _ => single_track("packed", data)?,
            };
            l.format = "packed";
            l
        }
        "ecm" => {
            // « jeu.bin.ecm » : le .cue de « jeu.bin » s'il est là (il lit le .ecm), sinon l'image seule.
            let inner = path.with_extension("");
            match companion(&inner) {
                Some(c) if ext_of(&c) != "ecm" => read_with(&c, password)?,
                _ => single_track("ecm", Data::Packed(ecm::open(&path)?))?,
            }
        }
        _ => bail!("err.discimg_unknown"),
    };
    check(&layout)?;
    crate::vlog!(
        "image",
        "{} : {} piste(s) — {}",
        path.display(),
        layout.tracks.len(),
        layout.tracks.iter().map(|t| format!("{} {:?} {} secteurs (prégap {}+{})", t.number, t.mode, t.length(), t.pregap, t.zero_pregap)).collect::<Vec<_>>().join(", ")
    );
    Ok(layout)
}

/// Une image d'une seule piste (contenu d'un .iso, ou d'un .bin sans description) : genre lu au début.
fn single_track(format: &'static str, data: Data) -> Result<Layout> {
    let len = data.len()?;
    let mut head = vec![0u8; 2352 * 17];
    let n = data.read_at(0, &mut head)?;
    const SYNC: [u8; 12] = [0, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0];
    let mode = if n >= 2352 && head[..12] == SYNC {
        if head[15] == 2 {
            Mode::Mode2Raw
        } else {
            Mode::Mode1Raw
        }
    } else if len % 2048 == 0 && len > 0 {
        Mode::Mode1
    } else {
        bail!("err.discimg_unknown");
    };
    let mut t = Track::new(1, 1, mode, 0);
    t.segs.push(data.seg(0, len, false));
    Ok(Layout { format, tracks: vec![t], catalog: None })
}

/// Vérifie que l'image est complète : toutes les pistes ont des données, tous les fichiers sont là.
fn check(l: &Layout) -> Result<()> {
    if l.tracks.is_empty() {
        bail!("err.discimg_damaged");
    }
    for t in &l.tracks {
        if t.length() == 0 {
            bail!("err.discimg_damaged");
        }
        for s in &t.segs {
            let (name, len, end) = match s {
                Seg::File { path, offset, bytes, .. } => (path.display().to_string(), std::fs::metadata(path).map_err(|_| anyhow!("err.discimg_missing: {}", path.display()))?.len(), offset + bytes),
                Seg::Packed { src, offset, bytes, .. } => (src.0.name(), src.0.len(), offset + bytes),
                Seg::Zero { .. } => continue,
            };
            // Le dernier secteur peut manquer en partie (il est complété par des zéros).
            if end > len + t.block() {
                bail!("err.discimg_cut: {name} ({len} < {end})");
            }
        }
    }
    Ok(())
}

impl Layout {
    pub fn sessions(&self) -> u32 {
        self.tracks.iter().map(|t| t.session).max().unwrap_or(1)
    }

    pub fn all_audio(&self) -> bool {
        self.tracks.iter().all(|t| t.mode.is_audio())
    }

    /// Un seul disque de fichiers : il devient un .iso.
    pub fn iso_able(&self) -> bool {
        self.tracks.len() == 1 && !self.tracks[0].mode.is_audio() && self.tracks[0].mode != Mode::Mode2Form2
    }

    /// Un .iso à coup sûr (le mode 2 peut cacher des secteurs vidéo qu'un .iso ne garde pas).
    pub fn iso_sure(&self) -> bool {
        self.iso_able() && !self.tracks[0].mode.is_mode2()
    }

    /// Secteurs gravés (prégaps et fin de piste compris), à partir du premier index 1.
    pub fn sectors(&self) -> u64 {
        self.tracks.iter().enumerate().map(|(i, t)| t.length() + t.postgap + if i > 0 { t.pregap + t.zero_pregap } else { 0 }).sum()
    }

    pub fn info(&self) -> Info {
        let audio = self.tracks.iter().filter(|t| t.mode.is_audio()).count() as u32;
        let tracks = self.tracks.len() as u32;
        let iso = self.iso_able();
        let bytes = if self.iso_able() { self.tracks[0].length() * 2048 } else { self.sectors() * 2048 };
        let seconds = self.tracks.iter().filter(|t| t.mode.is_audio()).map(|t| t.length()).sum::<u64>() / FRAMES;
        let label = if iso { self.read_label().unwrap_or_default() } else { String::new() };
        Info {
            format: self.format.to_string(),
            tracks,
            audio,
            data: tracks - audio,
            iso,
            raw: !self.iso_sure(),
            windows: self.iso_able() || self.all_audio(),
            sessions: self.sessions(),
            bytes,
            seconds,
            label,
            fits: crate::disc::fits(bytes),
        }
    }

    /// Nom du disque lu dans le système de fichiers ISO 9660 de la piste de données.
    fn read_label(&self) -> Option<String> {
        let t = &self.tracks[0];
        let mut r = TrackReader::new(t);
        r.skip(t.pregap + 16).ok()?;
        let mut sector = vec![0u8; t.block() as usize];
        r.next(&mut sector).ok()?;
        let user = user_data(t.mode, t.main(&sector))?;
        if &user[1..6] != b"CD001" {
            return None;
        }
        Some(String::from_utf8_lossy(&user[40..72]).trim().to_string())
    }
}

/// Les 2048 octets de fichiers d'un secteur de données ; rien pour un secteur vidéo (mode 2 forme 2).
fn user_data(mode: Mode, s: &[u8]) -> Option<&[u8]> {
    match mode {
        Mode::Mode1 | Mode::Mode2Form1 => Some(&s[..2048]),
        Mode::Mode1Raw => Some(&s[16..2064]),
        // Sous-en-tête (8 octets) : bit 0x20 de l'octet 2 = forme 2.
        Mode::Mode2 => (s[2] & 0x20 == 0).then(|| &s[8..2056]),
        Mode::Mode2Raw => (s[18] & 0x20 == 0).then(|| &s[24..2072]),
        Mode::Audio | Mode::Mode2Form2 => None,
    }
}

/// Lecture des secteurs d'une piste, morceau après morceau.
struct TrackReader<'a> {
    track: &'a Track,
    seg: usize,
    pos: u64,
    file: Option<File>,
}

impl<'a> TrackReader<'a> {
    fn new(track: &'a Track) -> Self {
        TrackReader { track, seg: 0, pos: 0, file: None }
    }

    /// Saute `n` secteurs.
    fn skip(&mut self, n: u64) -> Result<()> {
        let mut left = n * self.track.block();
        while left > 0 && self.seg < self.track.segs.len() {
            let room = self.track.segs[self.seg].bytes() - self.pos;
            if left < room {
                self.pos += left;
                left = 0;
            } else {
                left -= room;
                self.seg += 1;
                self.pos = 0;
                self.file = None;
            }
        }
        Ok(())
    }

    /// Lit le secteur suivant (complété par des zéros à la fin des données). Musique : remise à l'endroit.
    fn next(&mut self, buf: &mut [u8]) -> Result<()> {
        let mut done = 0;
        while done < buf.len() {
            let Some(seg) = self.track.segs.get(self.seg) else {
                buf[done..].fill(0);
                return Ok(());
            };
            let room = (seg.bytes() - self.pos) as usize;
            let n = room.min(buf.len() - done);
            match seg {
                Seg::Zero { .. } => buf[done..done + n].fill(0),
                Seg::Packed { src, offset, big_endian, .. } => {
                    let got = read_full(&*src.0, offset + self.pos, &mut buf[done..done + n])?;
                    buf[done + got..done + n].fill(0);
                    if *big_endian {
                        for pair in buf[done..done + n].chunks_exact_mut(2) {
                            pair.swap(0, 1);
                        }
                    }
                }
                Seg::File { path, offset, big_endian, .. } => {
                    if self.file.is_none() {
                        let mut f = File::open(path).map_err(|_| anyhow!("err.discimg_missing: {}", path.display()))?;
                        f.seek(SeekFrom::Start(offset + self.pos))?;
                        self.file = Some(f);
                    }
                    let f = self.file.as_mut().unwrap();
                    let mut got = 0;
                    while got < n {
                        let k = f.read(&mut buf[done + got..done + n])?;
                        if k == 0 {
                            break;
                        }
                        got += k;
                    }
                    // Fichier plus court que prévu (dernier secteur) : zéros.
                    buf[done + got..done + n].fill(0);
                    if *big_endian {
                        for pair in buf[done..done + n].chunks_exact_mut(2) {
                            pair.swap(0, 1);
                        }
                    }
                }
            }
            done += n;
            self.pos += n as u64;
            if self.pos >= seg.bytes() {
                self.seg += 1;
                self.pos = 0;
                self.file = None;
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------------
// Lecture des formats
// ---------------------------------------------------------------------------------------------------

/// « mm:ss:ff » → secteurs.
fn msf(s: &str) -> Option<u64> {
    let p: Vec<&str> = s.split(':').collect();
    if p.len() != 3 {
        return None;
    }
    let (m, s, f) = (p[0].trim().parse::<u64>().ok()?, p[1].trim().parse::<u64>().ok()?, p[2].trim().parse::<u64>().ok()?);
    Some((m * 60 + s) * FRAMES + f)
}

fn msf_text(sectors: u64) -> String {
    format!("{:02}:{:02}:{:02}", sectors / FRAMES / 60, sectors / FRAMES % 60, sectors % FRAMES)
}

/// Mots d'une ligne ; les textes entre guillemets restent entiers.
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut had = false;
    for c in line.chars() {
        if c == '"' {
            quoted = !quoted;
            had = true;
        } else if c.is_whitespace() && !quoted {
            if had || !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
                had = false;
            }
        } else {
            cur.push(c);
        }
    }
    if had || !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Texte d'un fichier : UTF-8, sinon Windows-1252 (fichiers .cue des vieux programmes Windows).
fn read_text(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path)?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    if bytes.iter().take(4096).any(|&b| b == 0) {
        bail!("err.discimg_unknown");
    }
    Ok(match std::str::from_utf8(bytes) {
        Ok(s) => s.to_string(),
        Err(_) => bytes.iter().map(|&b| b as char).collect(),
    })
}

/// Fichier nommé dans un .cue ou un .toc : à côté de lui ; sinon le même nom en majuscules ou minuscules ;
/// sinon, s'il est seul, le fichier qui porte le nom de l'image (`fallback`).
fn find_file(dir: &Path, name: &str, fallback: Option<&Path>) -> PathBuf {
    let name = name.replace('\\', "/");
    let direct = dir.join(&name);
    if direct.is_file() {
        return direct;
    }
    let base = Path::new(&name).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(name.clone());
    if dir.join(&base).is_file() {
        return dir.join(&base);
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().eq_ignore_ascii_case(&base) {
                return e.path();
            }
        }
    }
    if let Some(f) = fallback {
        if f.is_file() {
            return f.to_path_buf();
        }
    }
    direct
}

/// Fichier de données nommé dans un .cue, .toc, .ccd : tel quel, sinon codé à côté (« nom.bin.ecm »).
fn open_data(dir: &Path, name: &str, fallback: Option<&Path>) -> Result<Data> {
    let p = find_file(dir, name, fallback);
    if p.is_file() {
        return Ok(Data::File(p));
    }
    let base = Path::new(&name.replace('\\', "/")).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    for ext in ["ecm", "gz", "xz"] {
        let alt = fallback.map(|f| PathBuf::from(format!("{}.{ext}", f.display())));
        let e = find_file(dir, &format!("{base}.{ext}"), alt.as_deref());
        if e.is_file() && ext_of(&e) == ext {
            return Ok(Data::Packed(if ext == "ecm" { ecm::open(&e)? } else { packed::open(&e)? }));
        }
    }
    Ok(Data::File(p))
}

/// Musique d'un fichier .wav : (début des sons, octets). Seul le format des CD est accepté
/// (PCM 16 bits, stéréo, 44 100 Hz).
fn wav_data(path: &Path) -> Result<(u64, u64)> {
    let mut f = File::open(path).map_err(|_| anyhow!("err.discimg_missing: {}", path.display()))?;
    let mut head = [0u8; 12];
    f.read_exact(&mut head).map_err(|_| anyhow!("err.discimg_audio_format"))?;
    if &head[0..4] != b"RIFF" || &head[8..12] != b"WAVE" {
        bail!("err.discimg_audio_format");
    }
    let mut pos = 12u64;
    let mut fmt_ok = false;
    loop {
        let mut ch = [0u8; 8];
        if f.read_exact(&mut ch).is_err() {
            bail!("err.discimg_audio_format");
        }
        let size = u32::from_le_bytes(ch[4..8].try_into().unwrap()) as u64;
        pos += 8;
        if &ch[0..4] == b"fmt " {
            let mut fm = vec![0u8; size.min(64) as usize];
            f.read_exact(&mut fm)?;
            let tag = u16::from_le_bytes([fm[0], fm[1]]);
            let channels = u16::from_le_bytes([fm[2], fm[3]]);
            let rate = u32::from_le_bytes(fm[4..8].try_into().unwrap());
            let bits = u16::from_le_bytes([fm[14], fm[15]]);
            fmt_ok = (tag == 1 || tag == 0xFFFE) && channels == 2 && rate == 44100 && bits == 16;
        } else if &ch[0..4] == b"data" {
            if !fmt_ok {
                bail!("err.discimg_audio_format");
            }
            let len = std::fs::metadata(path)?.len();
            return Ok((pos, size.min(len - pos)));
        }
        pos += size + (size & 1);
        f.seek(SeekFrom::Start(pos))?;
    }
}

/// CUE/BIN (CDRWIN, ImgBurn, Alcohol…).
fn parse_cue(path: &Path) -> Result<Layout> {
    let text = read_text(path)?;
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    // Fichier de l'image qui porte le nom du .cue (fichier renommé sans changer le .cue).
    parse_cue_text(&text, dir, &path.with_extension("bin"), None)
}

/// Lecture d'un texte .cue ; `forced` : les données de toutes les lignes « FILE » (images MagicISO).
fn parse_cue_text(text: &str, dir: &Path, stem: &Path, forced: Option<Data>) -> Result<Layout> {
    let stem = stem.to_path_buf();

    #[derive(Clone)]
    struct F {
        data: Data,
        base: u64,
        len: u64,
        big_endian: bool,
    }
    struct T {
        file: usize,
        track: Track,
        index0: Option<u64>,
        index1: Option<u64>,
        more: Vec<u64>,
    }
    let mut files: Vec<F> = Vec::new();
    let mut tracks: Vec<T> = Vec::new();
    let mut catalog = None;
    let mut session = 1u32;
    let one_file = text.lines().filter(|l| l.trim_start().to_uppercase().starts_with("FILE")).count() == 1;
    for line in text.lines() {
        let w = words(line);
        let Some(cmd) = w.first().map(|c| c.to_uppercase()) else { continue };
        match cmd.as_str() {
            "FILE" => {
                let name = w.get(1).cloned().unwrap_or_default();
                let kind = w.get(2).map(|k| k.to_uppercase()).unwrap_or_else(|| "BINARY".into());
                let (data, base, len, big_endian) = match kind.as_str() {
                    "BINARY" | "MOTOROLA" => {
                        let d = match &forced {
                            Some(d) => d.clone(),
                            None => open_data(dir, &name, if one_file { Some(&stem) } else { None })?,
                        };
                        let len = d.len()?;
                        (d, 0, len, kind == "MOTOROLA")
                    }
                    "WAVE" => {
                        let p = find_file(dir, &name, None);
                        if ext_of(&p) != "wav" {
                            bail!("err.discimg_audio_format: {}", p.display());
                        }
                        let (b, l) = wav_data(&p)?;
                        (Data::File(p), b, l, false)
                    }
                    _ => bail!("err.discimg_audio_format: {kind}"),
                };
                files.push(F { data, base, len, big_endian });
            }
            "TRACK" => {
                if files.is_empty() {
                    bail!("err.discimg_damaged");
                }
                let number = w.get(1).and_then(|n| n.parse().ok()).unwrap_or(tracks.len() as u32 + 1);
                let (mode, sub) = match w.get(2).map(|m| m.to_uppercase()).unwrap_or_default().as_str() {
                    "AUDIO" => (Mode::Audio, 0),
                    "CDG" => (Mode::Audio, 96),
                    "MODE1/2048" => (Mode::Mode1, 0),
                    "MODE1/2352" => (Mode::Mode1Raw, 0),
                    "MODE2/2048" => (Mode::Mode2Form1, 0),
                    "MODE2/2324" => (Mode::Mode2Form2, 0),
                    "MODE2/2336" | "CDI/2336" => (Mode::Mode2, 0),
                    "MODE2/2352" | "CDI/2352" => (Mode::Mode2Raw, 0),
                    _ => bail!("err.discimg_unsupported: {line}"),
                };
                tracks.push(T { file: files.len() - 1, track: Track::new(number, session, mode, sub), index0: None, index1: None, more: Vec::new() });
            }
            "INDEX" => {
                let Some(t) = tracks.last_mut() else { continue };
                let n: u32 = w.get(1).and_then(|n| n.parse().ok()).unwrap_or(1);
                let at = w.get(2).and_then(|s| msf(s)).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
                match n {
                    0 => t.index0 = Some(at),
                    1 => t.index1 = Some(at),
                    _ => t.more.push(at),
                }
            }
            "PREGAP" => {
                if let (Some(t), Some(n)) = (tracks.last_mut(), w.get(1).and_then(|s| msf(s))) {
                    t.track.zero_pregap = n;
                }
            }
            "POSTGAP" => {
                if let (Some(t), Some(n)) = (tracks.last_mut(), w.get(1).and_then(|s| msf(s))) {
                    t.track.postgap = n;
                }
            }
            "FLAGS" => {
                if let Some(t) = tracks.last_mut() {
                    for f in &w[1..] {
                        match f.to_uppercase().as_str() {
                            "DCP" => t.track.copy = true,
                            "PRE" => t.track.preemph = true,
                            "4CH" => t.track.four_ch = true,
                            _ => {}
                        }
                    }
                }
            }
            "ISRC" => {
                if let Some(t) = tracks.last_mut() {
                    t.track.isrc = w.get(1).cloned();
                }
            }
            "CATALOG" => catalog = w.get(1).cloned(),
            "REM" => {
                // « REM SESSION 02 » (images Redump de disques en plusieurs sessions).
                if w.get(1).is_some_and(|x| x.eq_ignore_ascii_case("SESSION")) {
                    session = w.get(2).and_then(|n| n.parse().ok()).unwrap_or(session);
                }
            }
            _ => {}
        }
    }
    if tracks.is_empty() {
        bail!("err.discimg_damaged");
    }
    // Place de chaque piste dans son fichier : de son début (index 0, sinon 1) au début de la suivante.
    // Les positions sont en secteurs, chaque piste avec sa propre taille de secteur.
    let idx1 = |t: &T| t.index1.or(t.index0);
    let start_of = |t: &T| -> Option<u64> { Some(t.index0.unwrap_or(idx1(t)?).min(idx1(t)?)) };
    let mut out = Vec::new();
    for (i, t) in tracks.iter().enumerate() {
        let f = &files[t.file];
        let one = idx1(t).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
        let start = start_of(t).unwrap_or(one);
        let same: Vec<&T> = tracks.iter().filter(|p| p.file == t.file).collect();
        let k = same.iter().position(|p| std::ptr::eq(*p, &tracks[i])).unwrap_or(0);
        let mut pos = f.base + start_of(same[0]).unwrap_or(0) * same[0].track.block();
        for j in 0..k {
            let a = start_of(same[j]).unwrap_or(0);
            let b = start_of(same[j + 1]).unwrap_or(a);
            pos += b.saturating_sub(a) * same[j].track.block();
        }
        let end = match same.get(k + 1) {
            Some(n) => pos + start_of(n).unwrap_or(start).saturating_sub(start) * t.track.block(),
            None => f.base + f.len,
        };
        let mut track = t.track.clone();
        track.segs.push(f.data.seg(pos, end.saturating_sub(pos), f.big_endian && track.mode.is_audio()));
        track.pregap = one - start;
        track.indexes = t.more.iter().filter(|&&m| m > one).map(|m| m - one).collect();
        out.push(track);
    }
    Ok(Layout { format: "cue", tracks: out, catalog })
}

fn be32(b: &[u8], at: usize) -> u64 {
    u32::from_be_bytes(b[at..at + 4].try_into().unwrap()) as u64
}

fn be64(b: &[u8], at: usize) -> u64 {
    u64::from_be_bytes(b[at..at + 8].try_into().unwrap())
}

/// Code de genre de piste de Nero → (genre, sous-canal).
fn nrg_mode(code: u8) -> Result<(Mode, u64)> {
    Ok(match code {
        0x00 => (Mode::Mode1, 0),
        0x02 => (Mode::Mode2Form1, 0),
        0x03 => (Mode::Mode2, 0),
        0x05 => (Mode::Mode1Raw, 0),
        0x06 => (Mode::Mode2Raw, 0),
        0x07 => (Mode::Audio, 0),
        0x0F => (Mode::Mode1Raw, 96),
        0x10 => (Mode::Audio, 96),
        0x11 => (Mode::Mode2Raw, 96),
        _ => bail!("err.discimg_unsupported: Nero {code:#04x}"),
    })
}

/// NRG (Nero Burning ROM). La description est à la fin du fichier : « NER5 » + position (8 octets),
/// ou « NERO » + position (4 octets) pour les anciennes images ; puis des blocs « nom, taille, contenu ».
fn parse_nrg(path: &Path) -> Result<Layout> {
    parse_nrg_data(&Data::File(path.to_path_buf()))
}

/// NRG lu dans un fichier, ou dans des données décodées (images MagicISO).
fn parse_nrg_data(data: &Data) -> Result<Layout> {
    let len = data.len()?;
    if len < 12 {
        bail!("err.discimg_damaged");
    }
    let mut tail = [0u8; 12];
    data.read_at(len - 12, &mut tail)?;
    let (v2, start) = if &tail[0..4] == b"NER5" {
        (true, be64(&tail, 4))
    } else if &tail[4..8] == b"NERO" {
        (false, be32(&tail, 8))
    } else {
        bail!("err.discimg_unknown");
    };
    if start >= len {
        bail!("err.discimg_damaged");
    }
    let mut rest = vec![0u8; (len - start).min(64 << 20) as usize];
    let n = data.read_at(start, &mut rest)?;
    rest.truncate(n);
    let mut chunks: Vec<(String, Vec<u8>)> = Vec::new();
    let mut at = 0usize;
    while at + 8 <= rest.len() {
        let id = String::from_utf8_lossy(&rest[at..at + 4]).to_string();
        let size = be32(&rest, at + 4) as usize;
        if id == "END!" || at + 8 + size > rest.len() {
            break;
        }
        chunks.push((id, rest[at + 8..at + 8 + size].to_vec()));
        at += 8 + size;
    }
    let mut tracks = Vec::new();
    let mut catalog = None;
    let mut session = 0u32;
    let mut number = 0u32;
    for (id, d) in &chunks {
        match id.as_str() {
            "DAOX" | "DAOI" => {
                session += 1;
                let entry = if id == "DAOX" { 42 } else { 30 };
                if d.len() < 22 {
                    bail!("err.discimg_damaged");
                }
                let mcn: String = d[4..17].iter().map(|&c| c as char).collect();
                if mcn.chars().all(|c| c.is_ascii_digit()) && mcn.chars().any(|c| c != '0') {
                    catalog = Some(mcn);
                }
                let first = d[20] as u32;
                for (i, e) in d[22..].chunks_exact(entry).enumerate() {
                    let size = u16::from_be_bytes([e[12], e[13]]) as u64;
                    let (mode, sub) = nrg_mode(e[14])?;
                    if size != mode.size() + sub || size == 0 {
                        bail!("err.discimg_damaged");
                    }
                    let (pre, beg, end) = if v2 { (be64(e, 18), be64(e, 26), be64(e, 34)) } else { (be32(e, 18), be32(e, 22), be32(e, 26)) };
                    // MagicISO écrit parfois une fin de piste au-delà des données : elle s'arrête où commence la fin du fichier.
                    let end = end.min(start);
                    if pre > beg || beg > end {
                        bail!("err.discimg_damaged");
                    }
                    let mut t = Track::new(first.max(1) + i as u32, session, mode, sub);
                    let isrc: String = e[0..12].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
                    if isrc.len() == 12 {
                        t.isrc = Some(isrc);
                    }
                    t.segs.push(data.seg(pre, end - pre, false));
                    t.pregap = (beg - pre) / size;
                    number = t.number;
                    tracks.push(t);
                }
            }
            "ETN2" | "ETNF" => {
                session += 1;
                let entry = if id == "ETN2" { 32 } else { 20 };
                for e in d.chunks_exact(entry) {
                    let (offset, bytes, code) = if id == "ETN2" { (be64(e, 0), be64(e, 8), e[19]) } else { (be32(e, 0), be32(e, 4), e[11]) };
                    let (mode, sub) = nrg_mode(code)?;
                    number += 1;
                    let mut t = Track::new(number, session, mode, sub);
                    t.segs.push(data.seg(offset, bytes, false));
                    tracks.push(t);
                }
            }
            _ => {}
        }
    }
    Ok(Layout { format: "nrg", tracks, catalog })
}

/// Nombre d'un fichier .ccd : décimal, ou « 0x… ».
fn ccd_num(v: &str) -> Option<i64> {
    let v = v.trim();
    match v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
        Some(h) => i64::from_str_radix(h, 16).ok(),
        None => v.parse().ok(),
    }
}

/// CCD/IMG/SUB (CloneCD). Le .img contient tous les secteurs complets (2352 octets) à la suite ;
/// le .sub (sous-canal) n'est pas nécessaire.
fn parse_ccd(path: &Path) -> Result<Layout> {
    let text = read_text(path)?;
    let mut sections: Vec<(String, std::collections::HashMap<String, String>)> = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if let Some(name) = l.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            sections.push((name.trim().to_lowercase(), Default::default()));
        } else if let (Some((k, v)), Some(s)) = (l.split_once('='), sections.last_mut()) {
            s.1.insert(k.trim().to_lowercase(), v.trim().to_string());
        }
    }
    if !sections.iter().any(|(n, _)| n == "clonecd") {
        bail!("err.discimg_unknown");
    }
    let get = |sec: &str, key: &str| sections.iter().find(|(n, _)| n == sec).and_then(|(_, m)| m.get(key)).and_then(|v| ccd_num(v));
    if get("disc", "datatracksscrambled").unwrap_or(0) != 0 {
        bail!("err.discimg_unsupported: DataTracksScrambled");
    }
    let catalog = sections.iter().find(|(n, _)| n == "disc").and_then(|(_, m)| m.get("catalog").cloned());
    let img = open_data(path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")), &format!("{}.img", path.file_stem().unwrap_or_default().to_string_lossy()), None)?;
    // Entrées de la table des matières : (session, point, contrôle, position).
    struct E {
        session: u32,
        point: i64,
        control: i64,
        plba: i64,
    }
    let entries: Vec<E> = sections
        .iter()
        .filter(|(n, _)| n.starts_with("entry "))
        .map(|(_, m)| {
            let g = |k: &str| m.get(k).and_then(|v| ccd_num(v)).unwrap_or(0);
            E { session: g("session").max(1) as u32, point: g("point"), control: g("control"), plba: g("plba") }
        })
        .collect();
    let mut tl: Vec<(u32, u32, i64, i64, Option<i64>, i64)> = Vec::new(); // (n°, session, contrôle, index1, index0, mode)
    for e in entries.iter().filter(|e| (1..=99).contains(&e.point)) {
        let sec = format!("track {}", e.point);
        let idx1 = get(&sec, "index 1").unwrap_or(e.plba);
        let idx0 = get(&sec, "index 0");
        let mode = get(&sec, "mode").unwrap_or(if e.control & 4 != 0 { 1 } else { 0 });
        tl.push((e.point as u32, e.session, e.control, idx1, idx0, mode));
    }
    tl.sort_by_key(|t| t.0);
    if tl.is_empty() {
        bail!("err.discimg_damaged");
    }
    let leadout = |session: u32| entries.iter().find(|e| e.point == 0xA2 && e.session == session).map(|e| e.plba);
    let img_len = img.len()?;
    let mut tracks = Vec::new();
    let mut offset = 0u64;
    for i in 0..tl.len() {
        let (n, session, control, idx1, idx0, mode) = tl[i];
        let start = idx0.unwrap_or(idx1).max(0).min(idx1.max(0));
        let end = match tl.get(i + 1) {
            Some(nx) if nx.1 == session => nx.4.unwrap_or(nx.3),
            _ => leadout(session).unwrap_or(((img_len / 2352) as i64).max(start)),
        };
        let len = (end - start).max(0) as u64;
        let m = match mode {
            0 => Mode::Audio,
            1 => Mode::Mode1Raw,
            2 => Mode::Mode2Raw,
            _ => bail!("err.discimg_unsupported: MODE={mode}"),
        };
        let mut t = Track::new(n, session, m, 0);
        t.segs.push(img.seg(offset * 2352, (len * 2352).min(img_len.saturating_sub(offset * 2352)), false));
        t.pregap = (idx1.max(0) - start) as u64;
        t.preemph = control & 1 != 0;
        t.copy = control & 2 != 0;
        t.four_ch = control & 8 != 0;
        offset += len;
        tracks.push(t);
    }
    Ok(Layout { format: "ccd", tracks, catalog })
}

/// Mots d'un fichier .toc : textes entre guillemets, commentaires « // » enlevés.
fn toc_words(text: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut cur = String::new();
        let mut quoted = false;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            if quoted {
                match c {
                    '\\' => {
                        if let Some(n) = chars.next() {
                            cur.push(n);
                        }
                    }
                    '"' => {
                        out.push((std::mem::take(&mut cur), true));
                        quoted = false;
                    }
                    _ => cur.push(c),
                }
            } else if c == '"' {
                if !cur.is_empty() {
                    out.push((std::mem::take(&mut cur), false));
                }
                quoted = true;
            } else if c == '/' && chars.peek() == Some(&'/') {
                break;
            } else if c.is_whitespace() || c == '{' || c == '}' || c == ',' {
                if !cur.is_empty() {
                    out.push((std::mem::take(&mut cur), false));
                }
                if c == '{' || c == '}' {
                    out.push((c.to_string(), false));
                }
            } else {
                cur.push(c);
            }
        }
        if !cur.is_empty() {
            out.push((cur, quoted));
        }
    }
    out
}

/// TOC (cdrdao, et les programmes qui l'utilisent : K3b, Brasero, gcdmaster…).
fn parse_toc(path: &Path) -> Result<Layout> {
    let text = read_text(path)?;
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let w = toc_words(&text);
    if !w.iter().any(|(x, q)| !q && x == "TRACK") {
        bail!("err.discimg_unknown");
    }
    let mut tracks: Vec<Track> = Vec::new();
    let mut catalog = None;
    let mut i = 0;
    // Longueur : « mm:ss:ff » (secteurs) ou un nombre (échantillons pour la musique, octets pour les données).
    let length = |s: &str, t: &Track| -> Option<u64> {
        if s.contains(':') {
            msf(s).map(|n| n * t.block())
        } else {
            s.parse::<u64>().ok().map(|n| if t.mode.is_audio() { n * 4 } else { n })
        }
    };
    let is_len = |s: &str| s.contains(':') || s.parse::<u64>().is_ok();
    while i < w.len() {
        let (word, quoted) = (&w[i].0, w[i].1);
        i += 1;
        if quoted {
            continue;
        }
        match word.as_str() {
            "CATALOG" => {
                catalog = w.get(i).map(|x| x.0.clone());
                i += 1;
            }
            "CD_TEXT" => {
                // Bloc { … } entier, blocs inclus.
                let mut depth = 0;
                while i < w.len() {
                    let (x, q) = (&w[i].0, w[i].1);
                    i += 1;
                    if !q && x == "{" {
                        depth += 1;
                    } else if !q && x == "}" {
                        depth -= 1;
                        if depth <= 0 {
                            break;
                        }
                    }
                }
            }
            "TRACK" => {
                let m = w.get(i).map(|x| x.0.as_str()).unwrap_or("");
                i += 1;
                let mode = match m {
                    "AUDIO" => Mode::Audio,
                    "MODE1" => Mode::Mode1,
                    "MODE1_RAW" => Mode::Mode1Raw,
                    "MODE2" | "MODE2_FORM_MIX" => Mode::Mode2,
                    "MODE2_FORM1" => Mode::Mode2Form1,
                    "MODE2_FORM2" => Mode::Mode2Form2,
                    "MODE2_RAW" => Mode::Mode2Raw,
                    _ => bail!("err.discimg_unsupported: TRACK {m}"),
                };
                let mut sub = 0;
                if let Some((x, false)) = w.get(i) {
                    if x == "RW" || x == "RW_RAW" {
                        sub = 96;
                        i += 1;
                    }
                }
                tracks.push(Track::new(tracks.len() as u32 + 1, 1, mode, sub));
            }
            "NO" => {
                let what = w.get(i).map(|x| x.0.clone()).unwrap_or_default();
                i += 1;
                if let Some(t) = tracks.last_mut() {
                    match what.as_str() {
                        "COPY" => t.copy = false,
                        "PRE_EMPHASIS" => t.preemph = false,
                        _ => {}
                    }
                }
            }
            "COPY" | "PRE_EMPHASIS" | "FOUR_CHANNEL_AUDIO" | "TWO_CHANNEL_AUDIO" => {
                if let Some(t) = tracks.last_mut() {
                    match word.as_str() {
                        "COPY" => t.copy = true,
                        "PRE_EMPHASIS" => t.preemph = true,
                        "FOUR_CHANNEL_AUDIO" => t.four_ch = true,
                        _ => t.four_ch = false,
                    }
                }
            }
            "ISRC" => {
                if let Some(t) = tracks.last_mut() {
                    t.isrc = w.get(i).map(|x| x.0.clone());
                }
                i += 1;
            }
            "SILENCE" | "ZERO" => {
                let s = w.get(i).map(|x| x.0.clone()).unwrap_or_default();
                i += 1;
                let t = tracks.last_mut().ok_or_else(|| anyhow!("err.discimg_damaged"))?;
                let bytes = length(&s, t).ok_or_else(|| anyhow!("err.discimg_damaged"))?;
                t.segs.push(Seg::Zero { bytes });
            }
            "FILE" | "AUDIOFILE" | "DATAFILE" => {
                let name = w.get(i).map(|x| x.0.clone()).unwrap_or_default();
                i += 1;
                let t = tracks.last_mut().ok_or_else(|| anyhow!("err.discimg_damaged"))?;
                let p = find_file(dir, &name, None);
                let data = if ext_of(&p) == "wav" { Data::File(p.clone()) } else { open_data(dir, &name, None)? };
                let file_len = data.len()?;
                let mut offset = 0u64;
                if let Some((x, false)) = w.get(i) {
                    if let Some(n) = x.strip_prefix('#') {
                        offset = n.parse().map_err(|_| anyhow!("err.discimg_damaged"))?;
                        i += 1;
                    }
                }
                let wav = word != "DATAFILE" && ext_of(&p) == "wav";
                let (base, avail, big_endian) = if wav {
                    let (b, l) = wav_data(&p)?;
                    (b, l, false)
                } else {
                    // Musique brute : octet fort d'abord, comme cdrdao l'attend.
                    (offset, file_len.saturating_sub(offset), word != "DATAFILE" && t.mode.is_audio())
                };
                let mut start = 0u64;
                if word != "DATAFILE" {
                    let s = w.get(i).map(|x| x.0.clone()).unwrap_or_default();
                    if is_len(&s) {
                        start = length(&s, t).unwrap_or(0);
                        i += 1;
                    }
                }
                let mut bytes = avail.saturating_sub(start);
                if let Some((x, false)) = w.get(i) {
                    if is_len(x) {
                        let n = length(x, t).unwrap_or(0);
                        if n > 0 {
                            bytes = n;
                        }
                        i += 1;
                    }
                }
                t.segs.push(data.seg(base + start, bytes, big_endian));
            }
            "FIFO" => bail!("err.discimg_unsupported: FIFO"),
            "START" => {
                let t = tracks.last_mut().ok_or_else(|| anyhow!("err.discimg_damaged"))?;
                match w.get(i).filter(|x| !x.1 && x.0.contains(':')) {
                    Some(x) => {
                        t.pregap = msf(&x.0).unwrap_or(0);
                        i += 1;
                    }
                    None => t.pregap = t.sectors(),
                }
            }
            "PREGAP" => {
                let s = w.get(i).map(|x| x.0.clone()).unwrap_or_default();
                i += 1;
                if let Some(t) = tracks.last_mut() {
                    t.zero_pregap = msf(&s).unwrap_or(0);
                }
            }
            "INDEX" => {
                let s = w.get(i).map(|x| x.0.clone()).unwrap_or_default();
                i += 1;
                if let (Some(t), Some(n)) = (tracks.last_mut(), msf(&s)) {
                    t.indexes.push(n);
                }
            }
            _ => {}
        }
    }
    Ok(Layout { format: "toc", tracks, catalog })
}

// ---------------------------------------------------------------------------------------------------
// Conversion
// ---------------------------------------------------------------------------------------------------

/// Résultat d'une conversion.
#[derive(Clone, Debug, Serialize)]
pub struct Converted {
    /// Le .iso, ou le .cue.
    pub out: String,
    /// Les .bin (conversion en .bin + .cue).
    pub bins: Vec<String>,
    pub bytes: u64,
}

/// Fichier de sortie proposé : à côté de l'image, sinon dans Téléchargements.
pub fn default_out(image: &Path, layout: &Layout) -> PathBuf {
    let image = &std::path::absolute(image).unwrap_or_else(|_| image.to_path_buf());
    let stem = image.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "image".into());
    let ext = if layout.iso_able() { "iso" } else { "cue" };
    let dir = image.parent().filter(|p| !p.as_os_str().is_empty() && writable(p)).map(Path::to_path_buf).unwrap_or_else(crate::installed::default_dir);
    crate::disc::free_path(&dir, &stem, ext)
}

fn writable(dir: &Path) -> bool {
    tempfile::Builder::new().prefix(".tamga-").tempfile_in(dir).is_ok()
}

/// Convertit l'image : en .iso (disque de fichiers), sinon en .bin + .cue. `out` : le .iso ou le .cue
/// voulu (son extension est corrigée si besoin). `progress(pourcentage)`.
pub fn convert(layout: &Layout, out: &Path, progress: &dyn Fn(u32)) -> Result<Converted> {
    if layout.sessions() > 1 {
        bail!("err.discimg_sessions");
    }
    if layout.iso_able() {
        let iso = out.with_extension("iso");
        match write_iso(layout, &iso, progress) {
            Ok(bytes) => return Ok(Converted { out: iso.to_string_lossy().into_owned(), bins: vec![], bytes }),
            // Mode 2 avec des secteurs vidéo : un .iso ne les garde pas → .bin + .cue.
            Err(e) if e.to_string() == "err.discimg_form2" => {}
            Err(e) => return Err(e),
        }
    }
    if layout.format == "cue" {
        bail!("err.discimg_already_bincue");
    }
    write_bincue(layout, &out.with_extension("cue"), progress)
}

/// La piste de données en .iso (2048 octets par secteur, à partir de l'index 1).
pub fn write_iso(layout: &Layout, out: &Path, progress: &dyn Fn(u32)) -> Result<u64> {
    let t = &layout.tracks[0];
    let parent = out.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if !parent.is_dir() {
        bail!("err.disc_out_dir");
    }
    let n = t.length();
    let tmp = tempfile::Builder::new().prefix(".tamga-").suffix(".part").tempfile_in(parent).map_err(|e| anyhow!("err.disc_copy_write: {e}"))?;
    let mut w = std::io::BufWriter::with_capacity(1 << 20, tmp.as_file());
    let mut r = TrackReader::new(t);
    r.skip(t.pregap)?;
    let mut sector = vec![0u8; t.block() as usize];
    let mut last = u32::MAX;
    for i in 0..n {
        r.next(&mut sector)?;
        let user = user_data(t.mode, t.main(&sector)).ok_or_else(|| anyhow!("err.discimg_form2"))?;
        w.write_all(user).map_err(|e| anyhow!("err.disc_copy_write: {e}"))?;
        let p = ((i + 1) * 100 / n) as u32;
        if p != last {
            last = p;
            progress(p.min(99));
        }
    }
    w.flush().map_err(|e| anyhow!("err.disc_copy_write: {e}"))?;
    drop(w);
    tmp.persist(out).map_err(|e| anyhow!("err.disc_copy_write: {e}"))?;
    progress(100);
    Ok(n * 2048)
}

/// .bin + .cue, une piste par .bin (comme Redump) : lisible par presque tous les programmes de gravure,
/// les émulateurs et CDEmu. Le sous-canal n'est pas gardé.
pub fn write_bincue(layout: &Layout, cue: &Path, progress: &dyn Fn(u32)) -> Result<Converted> {
    let dir = cue.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if !dir.is_dir() {
        bail!("err.disc_out_dir");
    }
    let stem = cue.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "image".into());
    let one = layout.tracks.len() == 1;
    let total: u64 = layout.tracks.iter().map(|t| t.sectors()).sum::<u64>().max(1);
    let mut done = 0u64;
    let mut text = String::new();
    if let Some(c) = &layout.catalog {
        text += &format!("CATALOG {c}\r\n");
    }
    let mut bins = Vec::new();
    let mut bytes = 0u64;
    let mut last = u32::MAX;
    for t in &layout.tracks {
        let name = if one { format!("{stem}.bin") } else { format!("{stem} (Track {:02}).bin", t.number) };
        let path = dir.join(&name);
        if path.exists() {
            bail!("err.disc_out_exists: {}", path.display());
        }
        let f = File::create(&path).map_err(|e| anyhow!("err.disc_copy_write: {e}"))?;
        bins.push(path.to_string_lossy().into_owned());
        let mut w = std::io::BufWriter::with_capacity(1 << 20, f);
        let mut r = TrackReader::new(t);
        let mut sector = vec![0u8; t.block() as usize];
        let size = t.mode.size() as usize;
        for _ in 0..t.sectors() {
            r.next(&mut sector)?;
            w.write_all(t.main(&sector)).map_err(|e| anyhow!("err.disc_copy_write: {e}"))?;
            bytes += size as u64;
            done += 1;
            let p = (done * 100 / total) as u32;
            if p != last {
                last = p;
                progress(p.min(99));
            }
        }
        w.flush().map_err(|e| anyhow!("err.disc_copy_write: {e}"))?;
        text += &format!("FILE \"{name}\" BINARY\r\n  TRACK {:02} {}\r\n", t.number, t.mode.cue());
        let mut flags = Vec::new();
        if t.copy {
            flags.push("DCP");
        }
        if t.four_ch {
            flags.push("4CH");
        }
        if t.preemph {
            flags.push("PRE");
        }
        if !flags.is_empty() {
            text += &format!("    FLAGS {}\r\n", flags.join(" "));
        }
        if let Some(i) = &t.isrc {
            text += &format!("    ISRC {i}\r\n");
        }
        if t.zero_pregap > 0 {
            text += &format!("    PREGAP {}\r\n", msf_text(t.zero_pregap));
        }
        if t.pregap > 0 {
            text += "    INDEX 00 00:00:00\r\n";
        }
        text += &format!("    INDEX 01 {}\r\n", msf_text(t.pregap));
        for (k, at) in t.indexes.iter().enumerate() {
            text += &format!("    INDEX {:02} {}\r\n", k + 2, msf_text(t.pregap + at));
        }
        if t.postgap > 0 {
            text += &format!("    POSTGAP {}\r\n", msf_text(t.postgap));
        }
    }
    std::fs::write(cue, text).map_err(|e| anyhow!("err.disc_copy_write: {e}"))?;
    progress(100);
    Ok(Converted { out: cue.to_string_lossy().into_owned(), bins, bytes })
}

// ---------------------------------------------------------------------------------------------------
// Gravure secteur par secteur (CD audio, Vidéo CD, disques de jeu…)
// ---------------------------------------------------------------------------------------------------

/// Fichiers préparés pour la gravure : le .toc de cdrdao (Linux), ou un fichier de sons par piste
/// (Windows). Les fichiers de travail disparaissent avec `_dir`.
pub struct Prepared {
    pub _dir: tempfile::TempDir,
    pub toc: PathBuf,
    /// cdrdao doit lire la musique brute à l'endroit (octet faible d'abord).
    pub swap: bool,
    /// Windows : une piste de musique par fichier (prégap de la piste suivante compris).
    pub tracks: Vec<PathBuf>,
}

/// Dossier de travail : dans le cache de l'utilisateur (le dossier « /tmp » est souvent en mémoire).
fn work_dir() -> Result<tempfile::TempDir> {
    let base = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("tamga");
    std::fs::create_dir_all(&base)?;
    Ok(tempfile::Builder::new().prefix("gravure-").tempdir_in(base)?)
}

/// Copie les données d'une piste dans un fichier (sans sous-canal, musique à l'endroit).
fn dump_track(t: &Track, from: u64, count: u64, out: &mut dyn Write) -> Result<()> {
    let mut r = TrackReader::new(t);
    r.skip(from)?;
    let mut sector = vec![0u8; t.block() as usize];
    for _ in 0..count {
        r.next(&mut sector)?;
        out.write_all(t.main(&sector))?;
    }
    Ok(())
}

/// Prépare la gravure avec cdrdao : un .toc qui lit les morceaux là où ils sont. Seules les pistes
/// avec un sous-canal, ou de la musique rangée autrement que la plupart, sont recopiées.
pub fn prepare_cdrdao(layout: &Layout) -> Result<Prepared> {
    let dir = work_dir()?;
    // Sens de la musique brute : celui de la plupart des morceaux (cdrdao --swap pour l'octet faible d'abord).
    let (mut le, mut be) = (0u64, 0u64);
    for t in layout.tracks.iter().filter(|t| t.mode.is_audio()) {
        for s in &t.segs {
            if let Seg::File { big_endian, bytes, .. } | Seg::Packed { big_endian, bytes, .. } = s {
                if *big_endian {
                    be += bytes;
                } else {
                    le += bytes;
                }
            }
        }
    }
    let swap = le >= be;
    let cd_type = if layout.tracks.iter().any(|t| t.mode.is_mode2()) {
        "CD_ROM_XA"
    } else if layout.all_audio() {
        "CD_DA"
    } else {
        "CD_ROM"
    };
    let mut toc = format!("{cd_type}\n");
    if let Some(c) = &layout.catalog {
        toc += &format!("CATALOG \"{c}\"\n");
    }
    let quote = |p: &Path| p.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\"");
    for t in &layout.tracks {
        toc += &format!("\nTRACK {}\n", t.mode.toc());
        if t.mode.is_audio() {
            toc += if t.copy { "COPY\n" } else { "NO COPY\n" };
            toc += if t.preemph { "PRE_EMPHASIS\n" } else { "NO PRE_EMPHASIS\n" };
            toc += if t.four_ch { "FOUR_CHANNEL_AUDIO\n" } else { "TWO_CHANNEL_AUDIO\n" };
            if let Some(i) = &t.isrc {
                toc += &format!("ISRC \"{i}\"\n");
            }
        } else if t.copy {
            toc += "COPY\n";
        }
        if t.zero_pregap > 0 {
            toc += &format!("PREGAP {}\n", msf_text(t.zero_pregap));
        }
        // Morceaux lisibles tels quels (pas de sous-canal, musique dans le sens choisi), sinon une copie.
        let direct = t.sub == 0
            && t.lead == 0
            && t.segs.iter().all(|s| match s {
                Seg::File { big_endian, .. } => !t.mode.is_audio() || *big_endian != swap,
                Seg::Zero { .. } => true,
                // Une source décodée n'est pas un fichier que cdrdao sait lire : copie.
                Seg::Packed { .. } => false,
            });
        let blocks = |b: u64| msf_text(b.div_ceil(t.mode.size()));
        if direct {
            for s in &t.segs {
                match s {
                    Seg::Zero { bytes } => toc += &format!("{} {}\n", if t.mode.is_audio() { "SILENCE" } else { "ZERO" }, blocks(*bytes)),
                    Seg::Packed { .. } => unreachable!(),
                    Seg::File { path, offset, bytes, .. } => {
                        if t.mode.is_audio() {
                            toc += &format!("FILE \"{}\" #{offset} 0 {}\n", quote(path), blocks(*bytes));
                        } else {
                            toc += &format!("DATAFILE \"{}\" #{offset} {}\n", quote(path), blocks(*bytes));
                        }
                    }
                }
            }
        } else {
            let p = dir.path().join(format!("piste-{:02}.bin", t.number));
            let mut w = std::io::BufWriter::new(File::create(&p)?);
            if t.mode.is_audio() && !swap {
                // cdrdao attend l'octet fort d'abord : on retourne la musique remise à l'endroit.
                let mut buf = Vec::new();
                dump_track(t, 0, t.sectors(), &mut buf)?;
                for pair in buf.chunks_exact_mut(2) {
                    pair.swap(0, 1);
                }
                w.write_all(&buf)?;
            } else {
                dump_track(t, 0, t.sectors(), &mut w)?;
            }
            w.flush()?;
            let kw = if t.mode.is_audio() { "FILE" } else { "DATAFILE" };
            let start = if t.mode.is_audio() { " 0" } else { "" };
            toc += &format!("{kw} \"{}\" #0{start} {}\n", quote(&p), msf_text(t.sectors()));
        }
        if t.pregap > 0 {
            toc += &format!("START {}\n", msf_text(t.pregap));
        }
        for at in &t.indexes {
            toc += &format!("INDEX {}\n", msf_text(*at));
        }
        if t.postgap > 0 {
            toc += &format!("{} {}\n", if t.mode.is_audio() { "SILENCE" } else { "ZERO" }, msf_text(t.postgap));
        }
    }
    let path = dir.path().join("disque.toc");
    std::fs::write(&path, toc)?;
    Ok(Prepared { _dir: dir, toc: path, swap, tracks: vec![] })
}

/// Prépare la gravure Windows (IMAPI2, CD audio seulement) : un fichier de sons par piste, à l'endroit.
/// Le prégap d'une piste est mis à la fin de la piste d'avant (le son du disque est le même).
pub fn prepare_windows_audio(layout: &Layout) -> Result<Prepared> {
    if !layout.all_audio() {
        bail!("err.discimg_windows_raw");
    }
    let dir = work_dir()?;
    let mut tracks = Vec::new();
    for (i, t) in layout.tracks.iter().enumerate() {
        let p = dir.path().join(format!("piste-{:02}.raw", t.number));
        let mut w = std::io::BufWriter::new(File::create(&p)?);
        dump_track(t, t.pregap, t.length(), &mut w)?;
        w.write_all(&vec![0u8; (t.postgap * 2352) as usize])?;
        if let Some(n) = layout.tracks.get(i + 1) {
            w.write_all(&vec![0u8; (n.zero_pregap * 2352) as usize])?;
            dump_track(n, 0, n.pregap, &mut w)?;
        }
        w.flush()?;
        tracks.push(p);
    }
    let toc = dir.path().join("rien");
    Ok(Prepared { _dir: dir, toc, swap: false, tracks })
}

/// Un CD audio fait de morceaux déjà convertis (musique brute, octet faible d'abord, secteurs entiers) :
/// une piste par morceau, `pause` secteurs de silence avant chaque piste sauf la première.
pub fn audio_layout(raws: &[(PathBuf, u64)], pause: u64) -> Layout {
    let tracks = raws
        .iter()
        .enumerate()
        .map(|(i, (path, bytes))| {
            let mut t = Track::new(i as u32 + 1, 1, Mode::Audio, 0);
            t.segs.push(Seg::File { path: path.clone(), offset: 0, bytes: *bytes, big_endian: false });
            if i > 0 {
                t.zero_pregap = pause;
            }
            t
        })
        .collect();
    Layout { format: "audio", tracks, catalog: None }
}

/// « Wrote 12 of 345 MB (Buffers 100%  99%). » (cdrdao) → 3.
pub fn cdrdao_percent(line: &str) -> Option<u32> {
    let rest = line.trim().strip_prefix("Wrote ")?;
    let mut it = rest.split_whitespace();
    let done: f64 = it.next()?.parse().ok()?;
    (it.next()? == "of").then_some(())?;
    let total: f64 = it.next()?.parse().ok()?;
    (total > 0.0).then(|| ((done * 100.0 / total) as u32).min(99))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une image ISO de `n` secteurs : secteur i rempli de l'octet i, descripteur ISO 9660 au secteur 16.
    fn iso_bytes(n: usize) -> Vec<u8> {
        let mut v = Vec::new();
        for i in 0..n {
            v.extend(std::iter::repeat_n((i % 251) as u8, 2048));
        }
        v[16 * 2048] = 1;
        v[16 * 2048 + 1..16 * 2048 + 6].copy_from_slice(b"CD001");
        let label = b"ESSAI_TAMGA                     ";
        v[16 * 2048 + 40..16 * 2048 + 72].copy_from_slice(label);
        v
    }

    /// Le même disque en secteurs complets (mode 1 brut) : synchro + en-tête + données + 288 octets.
    fn raw_mode1(iso: &[u8]) -> Vec<u8> {
        let mut v = Vec::new();
        for (i, s) in iso.chunks(2048).enumerate() {
            let mut sec = vec![0u8; 2352];
            sec[1..11].fill(0xFF);
            sec[12] = (i / 4500) as u8;
            sec[15] = 1;
            sec[16..2064].copy_from_slice(s);
            v.extend(sec);
        }
        v
    }

    /// Musique d'essai : `n` secteurs, échantillons qui montent (octet faible d'abord).
    fn audio(n: usize, seed: u16) -> Vec<u8> {
        let mut v = Vec::new();
        for i in 0..n * 588 {
            let s = (i as u16).wrapping_mul(7).wrapping_add(seed);
            v.extend(s.to_le_bytes());
            v.extend(s.wrapping_add(1).to_le_bytes());
        }
        v
    }

    #[test]
    fn msf_and_words() {
        assert_eq!(msf("00:02:00"), Some(150));
        assert_eq!(msf("01:00:10"), Some(4510));
        assert_eq!(msf("x"), None);
        assert_eq!(msf_text(4510), "01:00:10");
        assert_eq!(words(r#"FILE "Mon disque (1).bin" BINARY"#), vec!["FILE", "Mon disque (1).bin", "BINARY"]);
        assert_eq!(cdrdao_percent("Wrote 12 of 345 MB (Buffers 100%  99%)."), Some(3));
        assert_eq!(cdrdao_percent("Writing track 01"), None);
    }

    #[test]
    fn cue_data_to_iso() {
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(40);
        std::fs::write(d.path().join("jeu.bin"), raw_mode1(&iso)).unwrap();
        std::fs::write(d.path().join("jeu.cue"), "FILE \"jeu.bin\" BINARY\n  TRACK 01 MODE1/2352\n    INDEX 01 00:00:00\n").unwrap();
        let l = read(&d.path().join("jeu.cue")).unwrap();
        assert!(l.iso_sure());
        let info = l.info();
        assert_eq!((info.tracks, info.audio, info.iso, info.raw, info.windows), (1, 0, true, false, true));
        assert_eq!(info.label, "ESSAI_TAMGA");
        assert_eq!(info.bytes, 40 * 2048);
        // Le .bin seul est reconnu (son .cue est à côté).
        assert!(is_other_image(&d.path().join("jeu.bin")));
        assert_eq!(read(&d.path().join("jeu.bin")).unwrap().tracks.len(), 1);
        let out = default_out(&d.path().join("jeu.cue"), &l);
        assert_eq!(out, d.path().join("jeu.iso"));
        let c = convert(&l, &out, &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.out).unwrap(), iso);
        // Un .cue qui ne devient pas un .iso : rien à convertir.
        std::fs::write(d.path().join("son.bin"), audio(300, 1)).unwrap();
        std::fs::write(d.path().join("son.cue"), "FILE \"son.bin\" BINARY\n TRACK 01 AUDIO\n INDEX 01 00:00:00\n").unwrap();
        let s = read(&d.path().join("son.cue")).unwrap();
        assert_eq!(convert(&s, &d.path().join("x.cue"), &|_| {}).unwrap_err().to_string(), "err.discimg_already_bincue");
    }

    #[test]
    fn cue_mixed_tracks_and_missing_files() {
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(320);
        let a = audio(400, 3);
        let b = audio(350, 9);
        let mut bin = iso.clone();
        bin.extend(vec![0u8; 150 * 2352]);
        bin.extend(&a);
        bin.extend(&b);
        std::fs::write(d.path().join("Mélange.bin"), &bin).unwrap();
        // Positions en secteurs : piste 2 à 320 (prégap) puis 470, piste 3 à 870.
        let cue = "REM écrit à la main\nFILE \"Mélange.bin\" BINARY\n  TRACK 01 MODE1/2048\n    INDEX 01 00:00:00\n  TRACK 02 AUDIO\n    FLAGS DCP\n    ISRC FRZ039800212\n    INDEX 00 00:04:20\n    INDEX 01 00:06:20\n  TRACK 03 AUDIO\n    INDEX 01 00:11:45\n";
        std::fs::write(d.path().join("Mélange.cue"), cue).unwrap();
        let l = read(&d.path().join("Mélange.cue")).unwrap();
        assert_eq!(l.tracks.len(), 3);
        assert_eq!((l.tracks[0].length(), l.tracks[1].pregap, l.tracks[1].length(), l.tracks[2].length()), (320, 150, 400, 350));
        assert!(l.tracks[1].copy);
        let info = l.info();
        assert_eq!((info.audio, info.data, info.iso, info.raw, info.windows), (2, 1, false, true, false));
        assert_eq!(info.seconds, 750 / 75);
        // En .bin + .cue : une piste par fichier, la musique identique.
        let out = d.path().join("sortie").join("Mélange.cue");
        std::fs::create_dir(d.path().join("sortie")).unwrap();
        let c = write_bincue(&l, &out, &|_| {}).unwrap();
        assert_eq!(c.bins.len(), 3);
        assert_eq!(std::fs::read(&c.bins[0]).unwrap(), iso);
        let t2 = std::fs::read(&c.bins[1]).unwrap();
        assert_eq!(&t2[150 * 2352..], &a[..]);
        assert_eq!(std::fs::read(&c.bins[2]).unwrap(), b);
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.contains("TRACK 02 AUDIO") && text.contains("INDEX 00 00:00:00") && text.contains("INDEX 01 00:02:00") && text.contains("FLAGS DCP"));
        // Relu : les mêmes pistes.
        let again = read(&out).unwrap();
        assert_eq!(again.tracks.iter().map(|t| (t.mode, t.length(), t.pregap)).collect::<Vec<_>>(), l.tracks.iter().map(|t| (t.mode, t.length(), t.pregap)).collect::<Vec<_>>());
        // Fichier manquant ou coupé : une phrase claire.
        std::fs::write(d.path().join("trou.cue"), "FILE \"absent.bin\" BINARY\n TRACK 01 MODE1/2048\n INDEX 01 00:00:00\n FILE \"absent2.bin\" BINARY\n TRACK 02 AUDIO\n INDEX 01 00:00:00\n").unwrap();
        assert!(read(&d.path().join("trou.cue")).unwrap_err().to_string().starts_with("err.discimg_missing"));
        std::fs::write(d.path().join("mp3.cue"), "FILE \"a.mp3\" MP3\n TRACK 01 AUDIO\n INDEX 01 00:00:00\n").unwrap();
        assert!(read(&d.path().join("mp3.cue")).unwrap_err().to_string().starts_with("err.discimg_audio_format"));
    }

    #[test]
    fn cue_wave_and_motorola() {
        let d = tempfile::tempdir().unwrap();
        let a = audio(300, 5);
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend(((36 + a.len()) as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes());
        wav.extend(2u16.to_le_bytes());
        wav.extend(44100u32.to_le_bytes());
        wav.extend((44100u32 * 4).to_le_bytes());
        wav.extend(4u16.to_le_bytes());
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend((a.len() as u32).to_le_bytes());
        wav.extend(&a);
        std::fs::write(d.path().join("01.wav"), &wav).unwrap();
        let mut moto = a.clone();
        for p in moto.chunks_exact_mut(2) {
            p.swap(0, 1);
        }
        std::fs::write(d.path().join("02.raw"), &moto).unwrap();
        std::fs::write(d.path().join("album.cue"), "FILE \"01.wav\" WAVE\n TRACK 01 AUDIO\n INDEX 01 00:00:00\nFILE \"02.raw\" MOTOROLA\n TRACK 02 AUDIO\n PREGAP 00:02:00\n INDEX 01 00:00:00\n").unwrap();
        let l = read(&d.path().join("album.cue")).unwrap();
        assert_eq!(l.tracks[1].zero_pregap, 150);
        std::fs::create_dir(d.path().join("o")).unwrap();
        // Format cue : on passe par write_bincue (convert refuse un .cue déjà en .bin/.cue).
        let c = write_bincue(&l, &d.path().join("o/album.cue"), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.bins[0]).unwrap(), a);
        assert_eq!(std::fs::read(&c.bins[1]).unwrap(), a);
        assert!(std::fs::read_to_string(&c.out).unwrap().contains("PREGAP 00:02:00"));
        // Windows : un fichier de sons par piste ; le silence du prégap à la fin de la piste 1.
        let p = prepare_windows_audio(&l).unwrap();
        assert_eq!(std::fs::metadata(&p.tracks[0]).unwrap().len(), (300 + 150) * 2352);
        assert_eq!(std::fs::read(&p.tracks[1]).unwrap(), a);
    }

    /// Une image Nero (nouveau format) : piste de données avec prégap de 150 secteurs, puis musique.
    fn nrg(d: &Path, iso: &[u8], a: &[u8], v2: bool) -> PathBuf {
        let mut f = Vec::new();
        f.extend(vec![0u8; 150 * 2048]);
        f.extend(iso);
        let t2 = f.len() as u64;
        f.extend(a);
        let end = f.len() as u64;
        let footer = f.len() as u64;
        let mut daox = Vec::new();
        daox.extend(0u32.to_be_bytes());
        daox.extend(b"0000000000000");
        daox.push(0);
        daox.extend([0u8, 0, 1, 2]);
        let mut entry = |isrc: &[u8; 12], size: u16, code: u8, pre: u64, beg: u64, end: u64| {
            daox.extend(isrc);
            daox.extend(size.to_be_bytes());
            daox.push(code);
            daox.push(0);
            daox.extend(0u16.to_be_bytes());
            if v2 {
                daox.extend(pre.to_be_bytes());
                daox.extend(beg.to_be_bytes());
                daox.extend(end.to_be_bytes());
            } else {
                daox.extend((pre as u32).to_be_bytes());
                daox.extend((beg as u32).to_be_bytes());
                daox.extend((end as u32).to_be_bytes());
            }
        };
        entry(&[0; 12], 2048, 0x00, 0, 150 * 2048, t2);
        entry(b"FRZ039800212", 2352, 0x07, t2, t2, end);
        let chunk = |id: &[u8], data: &[u8], f: &mut Vec<u8>| {
            f.extend(id);
            f.extend((data.len() as u32).to_be_bytes());
            f.extend(data);
        };
        chunk(b"CUEX", &[0u8; 16], &mut f);
        chunk(if v2 { b"DAOX" } else { b"DAOI" }, &daox, &mut f);
        chunk(b"SINF", &2u32.to_be_bytes(), &mut f);
        chunk(b"END!", &[], &mut f);
        if v2 {
            f.extend(b"NER5");
            f.extend(footer.to_be_bytes());
        } else {
            f.extend(b"NERO");
            f.extend((footer as u32).to_be_bytes());
        }
        let p = d.join(if v2 { "nero.nrg" } else { "vieux.nrg" });
        std::fs::write(&p, f).unwrap();
        p
    }

    #[test]
    fn nero_images() {
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(300);
        let a = audio(320, 2);
        for v2 in [true, false] {
            let p = nrg(d.path(), &iso, &a, v2);
            let l = read(&p).unwrap();
            assert_eq!(l.tracks.len(), 2);
            assert_eq!((l.tracks[0].mode, l.tracks[0].pregap, l.tracks[0].length()), (Mode::Mode1, 150, 300));
            assert_eq!((l.tracks[1].mode, l.tracks[1].length()), (Mode::Audio, 320));
            assert_eq!(l.tracks[1].isrc.as_deref(), Some("FRZ039800212"));
            let c = convert(&l, &default_out(&p, &l), &|_| {}).unwrap();
            assert!(c.out.ends_with(".cue"));
            assert_eq!(std::fs::read(&c.bins[0]).unwrap()[150 * 2048..], iso[..]);
            assert_eq!(std::fs::read(&c.bins[1]).unwrap(), a);
        }
        // Une image Nero d'un disque de fichiers seul → .iso.
        let mut f = vec![0u8; 0];
        f.extend(&iso);
        let footer = f.len() as u64;
        let mut etn = Vec::new();
        etn.extend(0u64.to_be_bytes());
        etn.extend((iso.len() as u64).to_be_bytes());
        etn.extend([0u8, 0, 0, 0]);
        etn.extend(0u32.to_be_bytes());
        etn.extend(0u64.to_be_bytes());
        f.extend(b"ETN2");
        f.extend((etn.len() as u32).to_be_bytes());
        f.extend(&etn);
        f.extend(b"END!\0\0\0\0NER5");
        f.extend(footer.to_be_bytes());
        let p = d.path().join("donnees.nrg");
        std::fs::write(&p, f).unwrap();
        let l = read(&p).unwrap();
        assert!(l.iso_sure());
        let c = convert(&l, &default_out(&p, &l), &|_| {}).unwrap();
        assert!(c.out.ends_with("donnees.iso"));
        assert_eq!(std::fs::read(&c.out).unwrap(), iso);
        // Pas une image Nero.
        std::fs::write(d.path().join("faux.nrg"), b"bonjour tout le monde").unwrap();
        assert_eq!(read(&d.path().join("faux.nrg")).unwrap_err().to_string(), "err.discimg_unknown");
    }

    #[test]
    fn clonecd_images() {
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(300);
        let a = audio(400, 4);
        let mut img = raw_mode1(&iso);
        img.extend(vec![0u8; 150 * 2352]);
        img.extend(&a);
        std::fs::write(d.path().join("Copie.img"), &img).unwrap();
        let ccd = "[CloneCD]\nVersion=3\n[Disc]\nTocEntries=5\nSessions=1\nDataTracksScrambled=0\nCDTextLength=0\n[Session 1]\nPreGapMode=1\nPreGapSubC=0\n\
[Entry 0]\nSession=1\nPoint=0xa0\nControl=0x04\nPLBA=4350\n[Entry 1]\nSession=1\nPoint=0xa1\nControl=0x00\nPLBA=29025\n\
[Entry 2]\nSession=1\nPoint=0xa2\nControl=0x00\nPLBA=850\n[Entry 3]\nSession=1\nPoint=0x01\nControl=0x04\nPLBA=0\n\
[Entry 4]\nSession=1\nPoint=0x02\nControl=0x02\nPLBA=450\n[TRACK 1]\nMODE=1\nINDEX 1=0\n[TRACK 2]\nMODE=0\nINDEX 0=300\nINDEX 1=450\n";
        std::fs::write(d.path().join("Copie.ccd"), ccd).unwrap();
        let l = read(&d.path().join("Copie.ccd")).unwrap();
        assert_eq!(l.tracks.len(), 2);
        assert_eq!((l.tracks[0].mode, l.tracks[0].length()), (Mode::Mode1Raw, 300));
        assert_eq!((l.tracks[1].mode, l.tracks[1].pregap, l.tracks[1].length()), (Mode::Audio, 150, 400));
        assert!(l.tracks[1].copy);
        let c = convert(&l, &default_out(&d.path().join("Copie.ccd"), &l), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.bins[0]).unwrap(), raw_mode1(&iso));
        assert_eq!(&std::fs::read(&c.bins[1]).unwrap()[150 * 2352..], &a[..]);
        // Données seules → .iso ; le .img seul est reconnu.
        std::fs::write(d.path().join("Seul.img"), raw_mode1(&iso)).unwrap();
        std::fs::write(d.path().join("Seul.ccd"), "[CloneCD]\nVersion=3\n[Entry 0]\nSession=1\nPoint=0x01\nControl=0x04\nPLBA=0\n[Entry 1]\nSession=1\nPoint=0xa2\nPLBA=300\n[TRACK 1]\nMODE=1\nINDEX 1=0\n").unwrap();
        let l = read(&d.path().join("Seul.img")).unwrap();
        let c = convert(&l, &default_out(&d.path().join("Seul.ccd"), &l), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.out).unwrap(), iso);
    }

    #[test]
    fn toc_images() {
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(300);
        let a = audio(300, 6);
        let mut be = a.clone();
        for p in be.chunks_exact_mut(2) {
            p.swap(0, 1);
        }
        let mut bin = iso.clone();
        bin.extend(&be);
        std::fs::write(d.path().join("data.bin"), &bin).unwrap();
        let toc = format!(
            "CD_ROM\n// copie\nCD_TEXT {{ LANGUAGE_MAP {{ 0 : EN }} LANGUAGE 0 {{ TITLE \"Essai\" }} }}\nTRACK MODE1\nNO COPY\nDATAFILE \"data.bin\" 00:04:00 // longueur\nZERO 00:02:00\n\nTRACK AUDIO\nCOPY\nISRC \"FRZ039800212\"\nSILENCE 00:01:00\nSTART\nFILE \"data.bin\" #{} 0 00:04:00\nINDEX 00:02:00\n",
            iso.len()
        );
        std::fs::write(d.path().join("disque.toc"), toc).unwrap();
        let l = read(&d.path().join("disque.toc")).unwrap();
        assert_eq!(l.tracks.len(), 2);
        assert_eq!((l.tracks[0].mode, l.tracks[0].length()), (Mode::Mode1, 450));
        assert_eq!((l.tracks[1].pregap, l.tracks[1].length(), l.tracks[1].indexes.clone()), (75, 300, vec![150]));
        assert!(l.tracks[1].copy && l.tracks[1].isrc.is_some());
        std::fs::create_dir(d.path().join("o")).unwrap();
        let c = write_bincue(&l, &d.path().join("o/disque.cue"), &|_| {}).unwrap();
        let mut want = iso.clone();
        want.extend(vec![0u8; 150 * 2048]);
        assert_eq!(std::fs::read(&c.bins[0]).unwrap(), want);
        let t2 = std::fs::read(&c.bins[1]).unwrap();
        assert_eq!(&t2[..75 * 2352], &vec![0u8; 75 * 2352][..]);
        assert_eq!(&t2[75 * 2352..], &a[..], "la musique brute du .toc est remise à l'endroit");
        // Un fichier qui n'est pas un .toc.
        std::fs::write(d.path().join("faux.toc"), "bonjour").unwrap();
        assert_eq!(read(&d.path().join("faux.toc")).unwrap_err().to_string(), "err.discimg_unknown");
    }

    #[test]
    fn ecm_images() {
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(300);
        // Secteurs complets avec leurs vrais codes de correction : le .ecm n'en garde que les données.
        let mut raw = Vec::new();
        for (i, s) in iso.chunks(2048).enumerate() {
            let lba = i + 150;
            let bcd = |n: usize| ((n / 10) << 4 | (n % 10)) as u8;
            raw.extend(ecm::mode1_sector(&[bcd(lba / 4500), bcd(lba / 75 % 60), bcd(lba % 75)], s));
        }
        let packed = ecm::tests::encode(&raw);
        assert!(packed.len() < 300 * 2060, "les secteurs sont reconnus et allégés");
        // « jeu.bin.ecm » avec son .cue qui nomme « jeu.bin » : le .ecm est lu à sa place.
        std::fs::write(d.path().join("jeu.bin.ecm"), packed).unwrap();
        std::fs::write(d.path().join("jeu.cue"), "FILE \"jeu.bin\" BINARY\n TRACK 01 MODE1/2352\n INDEX 01 00:00:00\n").unwrap();
        let l = read(&d.path().join("jeu.cue")).unwrap();
        assert!(matches!(l.tracks[0].segs[0], Seg::Packed { .. }));
        let c = convert(&l, &d.path().join("jeu.iso"), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.out).unwrap(), iso);
        // Le .ecm ouvert directement : même résultat ; et les secteurs refaits sont identiques à l'original.
        let l = read(&d.path().join("jeu.bin.ecm")).unwrap();
        assert_eq!(l.format, "cue");
        let src = ecm::open(&d.path().join("jeu.bin.ecm")).unwrap();
        let mut back = vec![0u8; raw.len()];
        assert_eq!(read_full(&*src.0, 0, &mut back).unwrap(), raw.len());
        assert_eq!(back, raw, "EDC/ECC refaits à l'identique");
        // Un .iso codé seul.
        std::fs::write(d.path().join("seul.iso.ecm"), ecm::tests::encode(&iso)).unwrap();
        let l = read(&d.path().join("seul.iso.ecm")).unwrap();
        assert_eq!((l.format, l.tracks[0].mode), ("ecm", Mode::Mode1));
        let c = convert(&l, &d.path().join("seul.iso"), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.out).unwrap(), iso);
    }

    #[test]
    fn isz_images() {
        let d = tempfile::tempdir().unwrap();
        let mut iso = iso_bytes(300);
        // Un morceau de zéros au milieu.
        iso[100 * 2048..110 * 2048].fill(0);
        for (name, block, pw) in [("a.isz", 8 * 2048, None), ("b.isz", 32 * 1024, None), ("c.isz", 16 * 2048, Some("secret"))] {
            std::fs::write(d.path().join(name), isz::tests::make(&iso, block, pw)).unwrap();
            let p = d.path().join(name);
            assert_eq!(needs_password(&p), pw.is_some());
            if pw.is_some() {
                assert_eq!(read(&p).unwrap_err().to_string(), "err.discimg_password");
                assert_eq!(read_with(&p, Some("faux")).unwrap_err().to_string(), "err.discimg_bad_password");
            }
            let l = read_with(&p, pw).unwrap();
            assert!(l.iso_sure());
            let c = convert(&l, &p.with_extension("iso"), &|_| {}).unwrap();
            assert_eq!(std::fs::read(&c.out).unwrap(), iso, "{name}");
        }
    }

    #[test]
    fn mds_images() {
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(300);
        let a = audio(320, 8);
        let mut mdf = iso.clone();
        mdf.extend(&a);
        std::fs::write(d.path().join("Disque.mdf"), &mdf).unwrap();
        std::fs::write(d.path().join("Disque.mds"), mds::tests::make(300, 320, "*.mdf")).unwrap();
        let l = read(&d.path().join("Disque.mds")).unwrap();
        assert_eq!(l.tracks.len(), 2);
        assert_eq!((l.tracks[0].mode, l.tracks[0].length(), l.tracks[0].zero_pregap), (Mode::Mode1, 300, 0));
        assert_eq!((l.tracks[1].mode, l.tracks[1].length(), l.tracks[1].zero_pregap), (Mode::Audio, 320, 150));
        assert!(is_other_image(&d.path().join("Disque.mdf")));
        let c = convert(&l, &default_out(&d.path().join("Disque.mds"), &l), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.bins[0]).unwrap(), iso);
        assert_eq!(std::fs::read(&c.bins[1]).unwrap(), a);
        assert!(std::fs::read_to_string(&c.out).unwrap().contains("PREGAP 00:02:00"));
        // Données seules → .iso.
        std::fs::write(d.path().join("Seul.mdf"), &iso).unwrap();
        let mut m = mds::tests::make(300, 320, "Seul.mdf");
        // Une seule piste : la musique n'est pas comptée (4 blocs au lieu de 5).
        m[88 + 10] = 4;
        std::fs::write(d.path().join("Seul.mds"), m).unwrap();
        let l = read(&d.path().join("Seul.mds")).unwrap();
        let c = convert(&l, &default_out(&d.path().join("Seul.mds"), &l), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.out).unwrap(), iso);
        // Version 2 (Alcohol 2.0, DAEMON Tools) : lue par mdx.rs (voir mdx_images) ; un faux est dit abîmé.
        let mut v2 = mds::tests::make(300, 320, "*.mdf");
        v2[16] = 2;
        std::fs::write(d.path().join("Nouveau.mds"), v2).unwrap();
        assert_eq!(read(&d.path().join("Nouveau.mds")).unwrap_err().to_string(), "err.discimg_damaged");
    }

    #[test]
    fn cdi_images() {
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(300);
        let a = audio(320, 5);
        let mut data = vec![0u8; 150 * 2352];
        data.extend(raw_mode1(&iso));
        data.extend(vec![0u8; 150 * 2352]);
        data.extend(&a);
        std::fs::write(d.path().join("jeu.cdi"), cdi::tests::make(&data, &[(1, 2, 150, 450), (0, 2, 150, 470)])).unwrap();
        let l = read(&d.path().join("jeu.cdi")).unwrap();
        assert_eq!(l.tracks.len(), 2);
        assert_eq!((l.tracks[0].mode, l.tracks[0].pregap, l.tracks[0].length()), (Mode::Mode1Raw, 150, 300));
        assert_eq!((l.tracks[1].mode, l.tracks[1].pregap, l.tracks[1].length()), (Mode::Audio, 150, 320));
        let c = convert(&l, &default_out(&d.path().join("jeu.cdi"), &l), &|_| {}).unwrap();
        assert_eq!(&std::fs::read(&c.bins[0]).unwrap()[150 * 2352..], &raw_mode1(&iso)[..]);
        assert_eq!(&std::fs::read(&c.bins[1]).unwrap()[150 * 2352..], &a[..]);
        // Données seules → .iso (le prégap du début n'y est pas).
        let mut data = vec![0u8; 150 * 2048];
        data.extend(&iso);
        std::fs::write(d.path().join("seul.cdi"), cdi::tests::make(&data, &[(1, 0, 150, 450)])).unwrap();
        let l = read(&d.path().join("seul.cdi")).unwrap();
        let c = convert(&l, &default_out(&d.path().join("seul.cdi"), &l), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.out).unwrap(), iso);
    }

    #[test]
    fn chd_images() {
        use ::chd::write::{ChdWriteOptions, ChdWriter};
        use std::io::Write as _;
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(300);
        let a = audio(322, 6);
        let mut frames = Vec::new();
        for s in raw_mode1(&iso).chunks(2352) {
            frames.extend(s);
            frames.extend([0u8; 96]);
        }
        // Piste 1 complétée à un multiple de 4 secteurs.
        frames.extend(vec![0u8; 2448 * (300usize.div_ceil(4) * 4 - 300)]);
        for s in a.chunks(2352) {
            // Musique octet fort d'abord dans un CHD.
            let mut be = s.to_vec();
            for p in be.chunks_exact_mut(2) {
                p.swap(0, 1);
            }
            frames.extend(be);
            frames.extend([0u8; 96]);
        }
        frames.extend(vec![0u8; 2448 * (322usize.div_ceil(4) * 4 - 322)]);
        let p = d.path().join("jeu.chd");
        let mut w = ChdWriter::new(std::fs::File::create(&p).unwrap(), ChdWriteOptions::cd().logical_bytes(frames.len() as u64)).unwrap();
        for (i, l) in ["TRACK:1 TYPE:MODE1_RAW SUBTYPE:NONE FRAMES:300 PREGAP:0 PGTYPE:MODE1 PGSUB:RW POSTGAP:0", "TRACK:2 TYPE:AUDIO SUBTYPE:NONE FRAMES:322 PREGAP:150 PGTYPE:MODE1 PGSUB:RW POSTGAP:0"].iter().enumerate() {
            let mut b = l.as_bytes().to_vec();
            b.push(0);
            w.set_metadata(::chd::metadata::KnownMetadata::CdRomTrack2, i as u32, &b[..], true).unwrap();
        }
        w.write_all(&frames).unwrap();
        w.finish().unwrap();
        let l = read(&p).unwrap();
        assert_eq!(l.tracks.len(), 2);
        assert_eq!((l.tracks[0].mode, l.tracks[0].length()), (Mode::Mode1Raw, 300));
        assert_eq!((l.tracks[1].mode, l.tracks[1].length(), l.tracks[1].zero_pregap), (Mode::Audio, 322, 150));
        let c = convert(&l, &default_out(&p, &l), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.bins[0]).unwrap(), raw_mode1(&iso));
        assert_eq!(std::fs::read(&c.bins[1]).unwrap(), a, "musique remise à l'endroit");
    }

    #[test]
    fn daa_gbi_images() {
        let d = tempfile::tempdir().unwrap();
        let mut iso = iso_bytes(300);
        // Du code x86 fictif, pour le filtre.
        for i in (40 * 2048..60 * 2048).step_by(7) {
            iso[i] = 0xE8;
        }
        for (name, v2, x86) in [("v1.daa", false, false), ("v2.daa", true, false), ("x86.daa", true, true)] {
            let p = d.path().join(name);
            std::fs::write(&p, daa::tests::make(&iso, v2, x86)).unwrap();
            let l = read(&p).unwrap();
            assert!(l.iso_sure(), "{name}");
            let c = convert(&l, &p.with_extension("iso"), &|_| {}).unwrap();
            assert_eq!(std::fs::read(&c.out).unwrap(), iso, "{name}");
        }
        assert!(!needs_password(&d.path().join("v1.daa")));
    }

    #[test]
    fn blindwrite_images() {
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(300);
        let a = audio(320, 5);
        for raw in [false, true] {
            let name = if raw { "brut" } else { "simple" };
            let mut data = if raw { raw_mode1(&iso) } else { iso.clone() };
            data.extend(vec![0u8; 150 * 2352]);
            data.extend(&a);
            // Fichiers renommés : le .b6t parle encore de « Disque.b00 ».
            std::fs::write(d.path().join(format!("{name}.b00")), &data).unwrap();
            let p = d.path().join(format!("{name}.b6t"));
            std::fs::write(&p, b6t::tests::make(300, 320, "Disque.b00", raw, false)).unwrap();
            let l = read(&p).unwrap();
            assert_eq!(l.catalog.as_deref(), Some("0123456789012"));
            assert_eq!(l.tracks.len(), 2);
            assert_eq!((l.tracks[0].pregap, l.tracks[0].zero_pregap, l.tracks[0].length()), (0, 0, 300));
            assert_eq!((l.tracks[1].mode, l.tracks[1].pregap, l.tracks[1].length()), (Mode::Audio, 150, 320));
            let c = convert(&l, &default_out(&p, &l), &|_| {}).unwrap();
            let first = std::fs::read(&c.bins[0]).unwrap();
            assert!(first == if raw { raw_mode1(&iso) } else { iso.clone() }, "{name}");
            assert!(std::fs::read(&c.bins[1]).unwrap()[150 * 2352..] == a[..], "{name}");
        }
        // Les 2 s avant la piste 1 gardées dans le fichier (comme le fait BlindWrite) : retirées de la piste.
        let mut data = vec![0u8; 150 * 2048];
        data.extend(&iso);
        data.extend(vec![0u8; 150 * 2352]);
        data.extend(&a);
        std::fs::write(d.path().join("debut.b00"), &data).unwrap();
        let p = d.path().join("debut.b6t");
        std::fs::write(&p, b6t::tests::make(300, 320, "debut.b00", false, true)).unwrap();
        let l = read(&p).unwrap();
        assert_eq!((l.tracks[0].pregap, l.tracks[0].zero_pregap, l.tracks[0].length()), (0, 0, 300));
        let c = convert(&l, &default_out(&p, &l), &|_| {}).unwrap();
        assert!(std::fs::read(&c.bins[0]).unwrap() == iso);
        assert!(std::fs::read(&c.bins[1]).unwrap()[150 * 2352..] == a[..]);
    }

    #[test]
    fn mdx_images() {
        use mdx::tests::{make, Piste};
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(300);
        let a = audio(320, 7);
        let mut a_pre = vec![0u8; 150 * 2352];
        a_pre.extend(&a);
        let dump = std::env::var("TAMGA_MDX_DUMP").ok();
        // Disque de fichiers ; disque mixte (prégap de la musique gardé ou non) ; compressé ou non ; chiffré
        // sans mot de passe choisi ou avec.
        for (name, group, encrypt, mixed, pregap_in_data, mdf) in [
            ("simple", 0, None, false, false, None),
            ("groupes", 16, None, false, false, None),
            ("cache", 0, Some(""), false, false, None),
            ("mixte", 8, Some(""), true, true, None),
            ("mixte2", 0, None, true, false, None),
            ("secret", 4, Some("motdepasse"), true, true, None),
            ("alcohol", 16, None, true, true, Some("alcohol.mdf")),
        ] {
            let mut pistes = vec![Piste { kind: 2, data: iso.clone(), pregap: 150, pregap_in_data: false }];
            if mixed {
                let data = if pregap_in_data { a_pre.clone() } else { a.clone() };
                pistes.push(Piste { kind: 1, data, pregap: 150, pregap_in_data });
            }
            let (image, mdf_data) = make(&pistes, group, encrypt, mdf);
            let p = d.path().join(if mdf.is_some() { format!("{name}.mds") } else { format!("{name}.mdx") });
            std::fs::write(&p, &image).unwrap();
            if let Some(m) = mdf {
                std::fs::write(d.path().join(m), &mdf_data).unwrap();
            }
            if let Some(dir) = &dump {
                std::fs::copy(&p, format!("{dir}/{}", p.file_name().unwrap().to_string_lossy())).unwrap();
                if let Some(m) = mdf {
                    std::fs::write(format!("{dir}/{m}"), &mdf_data).unwrap();
                }
            }
            let password = encrypt.filter(|p| !p.is_empty());
            if let Some(pw) = password {
                assert!(needs_password(&p), "{name}");
                assert_eq!(read(&p).unwrap_err().to_string(), "err.discimg_password", "{name}");
                assert_eq!(read_with(&p, Some("faux")).unwrap_err().to_string(), "err.discimg_bad_password", "{name}");
                let l = read_with(&p, Some(pw)).unwrap();
                assert_eq!(l.tracks.len(), 2);
            } else {
                assert!(!needs_password(&p), "{name}");
            }
            let l = read_with(&p, password).unwrap();
            assert_eq!(l.format, "mdx");
            assert_eq!((l.tracks[0].pregap, l.tracks[0].zero_pregap, l.tracks[0].length()), (0, 0, 300), "{name}");
            let c = convert(&l, &default_out(&p, &l), &|_| {}).unwrap();
            if mixed {
                assert_eq!((l.tracks[1].mode, l.tracks[1].length()), (Mode::Audio, 320), "{name}");
                assert_eq!(l.tracks[1].pregap + l.tracks[1].zero_pregap, 150, "{name}");
                assert!(std::fs::read(&c.bins[0]).unwrap() == iso, "{name}");
                let t2 = std::fs::read(&c.bins[1]).unwrap();
                assert!(t2[t2.len() - a.len()..] == a[..], "{name}");
            } else {
                assert!(std::fs::read(&c.out).unwrap() == iso, "{name}");
            }
        }
    }

    #[test]
    fn uif_images() {
        let d = tempfile::tempdir().unwrap();
        let mut iso = iso_bytes(300);
        iso[64 * 2048..96 * 2048].fill(0);
        let p = d.path().join("magic.uif");
        std::fs::write(&p, uif::tests::make(&iso, None)).unwrap();
        let l = read(&p).unwrap();
        let c = convert(&l, &p.with_extension("iso"), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.out).unwrap(), iso);
        let p = d.path().join("secret.uif");
        std::fs::write(&p, uif::tests::make(&iso, Some("motdepasse"))).unwrap();
        assert!(needs_password(&p));
        assert_eq!(read(&p).unwrap_err().to_string(), "err.discimg_password");
        assert_eq!(read_with(&p, Some("faux")).unwrap_err().to_string(), "err.discimg_bad_password");
        let l = read_with(&p, Some("motdepasse")).unwrap();
        let c = convert(&l, &p.with_extension("iso"), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.out).unwrap(), iso);
    }

    #[test]
    fn cso_gz_xz_images() {
        use std::io::Write as _;
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(300);
        let p = d.path().join("jeu.cso");
        std::fs::write(&p, cso::tests::make(&iso, 2048)).unwrap();
        let l = read(&p).unwrap();
        let c = convert(&l, &p.with_extension("iso"), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.out).unwrap(), iso);
        // .iso.gz et .iso.xz.
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(&iso).unwrap();
        std::fs::write(d.path().join("a.iso.gz"), gz.finish().unwrap()).unwrap();
        let mut xz = liblzma::write::XzEncoder::new(Vec::new(), 6);
        xz.write_all(&iso).unwrap();
        std::fs::write(d.path().join("b.iso.xz"), xz.finish().unwrap()).unwrap();
        for (name, out) in [("a.iso.gz", "a.iso"), ("b.iso.xz", "b.iso")] {
            let p = d.path().join(name);
            assert!(is_other_image(&p));
            let l = read(&p).unwrap();
            assert_eq!(l.info().label, "ESSAI_TAMGA");
            let c = convert(&l, &d.path().join(out), &|_| {}).unwrap();
            assert_eq!(std::fs::read(&c.out).unwrap(), iso, "{name}");
        }
        // Un .bin compressé nommé par son .cue : ouvert par le .cue, ou directement (le .cue est trouvé).
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(&raw_mode1(&iso)).unwrap();
        std::fs::write(d.path().join("c.bin.gz"), gz.finish().unwrap()).unwrap();
        std::fs::write(d.path().join("c.cue"), "FILE \"c.bin\" BINARY\n TRACK 01 MODE1/2352\n INDEX 01 00:00:00\n").unwrap();
        for open in ["c.cue", "c.bin.gz"] {
            let l = read(&d.path().join(open)).unwrap();
            assert_eq!(l.format, "cue", "{open}");
            let c = convert(&l, &d.path().join("c.iso"), &|_| {}).unwrap();
            assert!(std::fs::read(&c.out).unwrap() == iso, "{open}");
        }
        // « a.iso.gz » ne prend pas le .cue d'un autre fichier du même nom.
        std::fs::write(d.path().join("a.cue"), "FILE \"autre.bin\" BINARY\n TRACK 01 MODE1/2352\n INDEX 01 00:00:00\n").unwrap();
        assert_eq!(read(&d.path().join("a.iso.gz")).unwrap().format, "packed");
    }

    #[test]
    fn c2d_cif_images() {
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(300);
        let a = audio(320, 3);
        let mut data = iso.clone();
        data.extend(vec![0u8; 150 * 2352]);
        data.extend(&a);
        // C2D : piste 1 (données), piste 2 (musique, index 0 puis 1).
        let p = d.path().join("roxio.c2d");
        let entries = [(1u8, 2048u32, 0u32, 299u32, 0u64, 1u8, 1u8), (0, 2352, 300, 449, 300 * 2048, 0, 2), (0, 2352, 450, 769, 300 * 2048 + 150 * 2352, 1, 2)];
        std::fs::write(&p, c2d::tests::make(&data, &entries)).unwrap();
        let l = read(&p).unwrap();
        assert_eq!(l.tracks.len(), 2);
        assert_eq!((l.tracks[1].pregap, l.tracks[1].length()), (150, 320));
        let c = convert(&l, &default_out(&p, &l), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.bins[0]).unwrap(), iso);
        assert_eq!(&std::fs::read(&c.bins[1]).unwrap()[150 * 2352..], &a[..]);
        // CIF : données mode 1, puis musique (une pause de 2 s entre les deux).
        let p = d.path().join("easy.cif");
        std::fs::write(&p, cif::tests::make(&[(1, 300, iso.clone()), (0, 320, a.clone())])).unwrap();
        let l = read(&p).unwrap();
        assert_eq!(l.tracks.len(), 2);
        assert_eq!((l.tracks[1].mode, l.tracks[1].zero_pregap, l.tracks[1].length()), (Mode::Audio, 150, 320));
        let c = convert(&l, &default_out(&p, &l), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.bins[0]).unwrap(), iso);
        assert_eq!(std::fs::read(&c.bins[1]).unwrap(), a);
        // Mode 2 forme 1 : 8 octets de sous-en-tête avant chaque secteur, sautés.
        let mut m2 = Vec::new();
        for s in iso.chunks(2048) {
            m2.extend([0u8, 0, 8, 0, 0, 0, 8, 0]);
            m2.extend(s);
        }
        let p = d.path().join("xa.cif");
        std::fs::write(&p, cif::tests::make(&[(2, 300, m2)])).unwrap();
        let l = read(&p).unwrap();
        let c = convert(&l, &default_out(&p, &l), &|_| {}).unwrap();
        assert_eq!(std::fs::read(&c.out).unwrap(), iso);
    }

    /// Le .toc préparé pour cdrdao est lu par cdrdao lui-même (s'il est là) : bonnes pistes, bonnes longueurs.
    #[test]
    fn cdrdao_toc() {
        let d = tempfile::tempdir().unwrap();
        let iso = iso_bytes(300);
        let a = audio(400, 7);
        let mut bin = raw_mode1(&iso);
        bin.extend(vec![0u8; 150 * 2352]);
        bin.extend(&a);
        std::fs::write(d.path().join("m.bin"), &bin).unwrap();
        std::fs::write(d.path().join("m.cue"), "FILE \"m.bin\" BINARY\n TRACK 01 MODE1/2352\n INDEX 01 00:00:00\n TRACK 02 AUDIO\n INDEX 00 00:04:00\n INDEX 01 00:06:00\n").unwrap();
        let l = read(&d.path().join("m.cue")).unwrap();
        let p = prepare_cdrdao(&l).unwrap();
        let toc = std::fs::read_to_string(&p.toc).unwrap();
        assert!(p.swap, "musique des .bin : octet faible d'abord → --swap");
        assert!(toc.starts_with("CD_ROM\n"), "{toc}");
        assert!(toc.contains("TRACK MODE1_RAW") && toc.contains("TRACK AUDIO") && toc.contains("START 00:02:00"), "{toc}");
        if cfg!(windows) || crate::distro::which("cdrdao").is_none() {
            eprintln!("cdrdao absent : relecture sautée");
            return;
        }
        let o = std::process::Command::new("cdrdao").args(["show-toc"]).arg(&p.toc).output().unwrap();
        let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success(), "{text}");
        assert!(text.contains("TRACK  2") && text.contains("PREGAP 00:02:00"), "{text}");
        let o = std::process::Command::new("cdrdao").args(["read-test"]).arg(&p.toc).output().unwrap();
        let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
        assert!(o.status.success(), "{text}");
        assert!(text.contains("Read 850 blocks"), "{text}");
    }
}
