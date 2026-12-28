//! VCD, SVCD et CVD : des vidéos sur un CD qui se lit sur un lecteur de salon. ffmpeg les convertit (VCD :
//! MPEG-1 352 × 288/240 ; SVCD : MPEG-2 480 × 576/480 ; CVD : MPEG-2 352 × 576/480 ; son MP2), vcdimager
//! en fait l'image du CD (.cue/.bin), gravée ensuite comme les autres images (cdrdao).
//!
//! « Remplir tout le disque » marche pour le SVCD et le CVD (leur qualité peut changer). Pas pour le VCD : sa
//! norme impose une qualité fixe (1 150 kbit/s), que les lecteurs attendent.

use crate::dvdvideo::{Encoding, Norm};
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Sorte de CD vidéo.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Vcd,
    Svcd,
    Cvd,
}

/// Un CD de 80 minutes (secteurs).
pub const CD80: u64 = 360_000;
/// Octets de vidéo d'un secteur de CD vidéo (mode 2, forme 2).
const FORM2: u64 = 2324;
/// Son : MP2 stéréo 224 kbit/s (les trois normes l'acceptent).
pub const AUDIO_KBPS: u32 = 224;
/// VCD : qualité fixe de la norme.
pub const VCD_VIDEO_KBPS: u32 = 1150;
/// SVCD et CVD : qualité la plus haute (le tout ne doit pas passer 2 778 kbit/s), qualité normale, et la plus
/// basse acceptable.
pub const MAX_VIDEO_KBPS: u32 = 2500;
pub const NORMAL_VIDEO_KBPS: u32 = 2000;
pub const MIN_VIDEO_KBPS: u32 = 600;

impl Kind {
    fn size(self, norm: Norm) -> (u32, u32) {
        let pal = norm == Norm::Pal;
        match self {
            Kind::Vcd => (352, if pal { 288 } else { 240 }),
            Kind::Svcd => (480, if pal { 576 } else { 480 }),
            Kind::Cvd => (352, if pal { 576 } else { 480 }),
        }
    }
    fn target(self, norm: Norm) -> &'static str {
        match (self, norm) {
            (Kind::Vcd, Norm::Pal) => "pal-vcd",
            (Kind::Vcd, Norm::Ntsc) => "ntsc-vcd",
            (_, Norm::Pal) => "pal-svcd",
            (_, Norm::Ntsc) => "ntsc-svcd",
        }
    }
}

/// Place pour la vidéo (octets) sur un CD de `sectors` secteurs avec `tracks` vidéos : le début du disque et
/// l'espace entre les pistes sont enlevés.
pub fn room(sectors: u64, tracks: usize) -> u64 {
    sectors.saturating_sub(600 + 300 * tracks as u64) * FORM2
}

/// Réglages choisis par TAMGA. Erreurs : err.vcd_too_long (trop long pour le CD).
pub fn choose(kind: Kind, seconds: &[f64], norm: Norm, fill: bool, sectors: u64) -> Result<Encoding> {
    let total: f64 = seconds.iter().sum();
    if total <= 0.0 {
        bail!("err.dvd_nothing");
    }
    let room_kbps = room(sectors, seconds.len()) as f64 * 8.0 / 1000.0 / total * 0.97 - AUDIO_KBPS as f64;
    let (width, height) = kind.size(norm);
    let (video_kbps, at_max) = if kind == Kind::Vcd {
        if room_kbps < VCD_VIDEO_KBPS as f64 {
            bail!("err.vcd_too_long");
        }
        (VCD_VIDEO_KBPS, false)
    } else {
        if room_kbps < MIN_VIDEO_KBPS as f64 {
            bail!("err.vcd_too_long");
        }
        let want = if fill { MAX_VIDEO_KBPS } else { NORMAL_VIDEO_KBPS } as f64;
        (room_kbps.min(want).floor() as u32, fill && room_kbps >= MAX_VIDEO_KBPS as f64)
    };
    // Place prise sur le CD, comptée comme les autres disques (secteurs de 2 048 octets) pour la barre.
    let used = (total * (video_kbps + AUDIO_KBPS) as f64 * 125.0 / FORM2 as f64 * 1.02) as u64 + 600 + 300 * seconds.len() as u64;
    let bytes = used * 2048;
    Ok(Encoding { width, height, wide: false, video_kbps, audio_kbps: AUDIO_KBPS, bytes, at_max })
}

/// Ce qu'il faut faire : les vidéos, la sorte de CD, la norme, remplir ou non.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Plan {
    pub videos: Vec<String>,
    #[serde(default)]
    pub kind: Kind,
    #[serde(default)]
    pub norm: Norm,
    #[serde(default = "yes")]
    pub fill: bool,
    #[serde(default)]
    pub title: String,
}

fn yes() -> bool {
    true
}

/// Outils qui manquent : ffmpeg, vcdimager, cdrdao (Linux).
pub fn tools_missing() -> Vec<&'static str> {
    let mut v = Vec::new();
    if crate::audiocd::tool("ffmpeg").is_none() || crate::audiocd::tool("ffprobe").is_none() {
        v.push("ffmpeg");
    }
    if cfg!(windows) {
        v.push("vcdimager");
        return v;
    }
    if crate::distro::which("vcdimager").is_none() {
        v.push("vcdimager");
    }
    if crate::distro::which("cdrdao").is_none() {
        v.push("cdrdao");
    }
    v
}

/// Installe ce qui manque (Linux, un mot de passe).
pub fn install_tools(sys: &crate::distro::SystemInfo, elevation: crate::install::Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    if cfg!(windows) {
        bail!("err.vcd_windows");
    }
    let missing = tools_missing();
    if missing.is_empty() {
        return Ok(());
    }
    let Some(m) = crate::sysrepo::Manager::detect(sys) else { bail!("err.vcd_need_tools") };
    let needs: Vec<crate::builddeps::Need> = missing.iter().map(|t| crate::builddeps::Need::Tool(t.to_string())).collect();
    crate::builddeps::install(&needs, m, elevation, on_line)?;
    if !tools_missing().is_empty() {
        bail!("err.vcd_need_tools");
    }
    Ok(())
}

/// Convertit une vidéo pour le CD vidéo (4:3, bandes noires s'il le faut ; silence si elle n'a pas de son).
fn encode(v: &crate::dvdvideo::Video, kind: Kind, enc: &Encoding, norm: Norm, out: &Path, progress: &dyn Fn(f64)) -> Result<()> {
    let ffmpeg = crate::audiocd::tool("ffmpeg").ok_or_else(|| anyhow!("err.audio_need_ffmpeg"))?;
    let mut c = Command::new(ffmpeg);
    c.args(["-nostdin", "-hide_banner", "-v", "error", "-nostats", "-y", "-i"]).arg(&v.path);
    if v.audio {
        c.args(["-map", "0:v:0", "-map", "0:a:0"]);
    } else {
        c.args(["-f", "lavfi", "-i", "anullsrc=r=44100:cl=stereo", "-map", "0:v:0", "-map", "1:a:0", "-shortest"]);
    }
    c.args(["-sn", "-dn", "-vf", &crate::dvdvideo::filter(v.dar, enc, norm)]);
    c.args(["-target", kind.target(norm)]);
    c.arg("-s").arg(format!("{}x{}", enc.width, enc.height));
    c.args(["-aspect", "4:3"]);
    if kind != Kind::Vcd {
        c.arg("-b:v").arg(format!("{}k", enc.video_kbps));
    }
    c.args(["-c:a", "mp2", "-ar", "44100", "-ac", "2"]).arg("-b:a").arg(format!("{}k", enc.audio_kbps));
    c.args(["-progress", "pipe:2"]).arg(out);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    crate::disc::run_lines(c, &mut |l| {
        if let Some(us) = l.trim().strip_prefix("out_time_us=").and_then(|x| x.parse::<f64>().ok()) {
            progress((us / 1_000_000.0 / v.seconds.max(0.1)).clamp(0.0, 1.0));
        }
    })
    .map_err(|e| anyhow!("err.dvd_convert: {} — {}", v.path, e.lines().last().unwrap_or("")))?;
    progress(1.0);
    Ok(())
}

/// Fait l'image du CD vidéo (`cue` ; le .bin à côté, même nom) : conversion (« convert »), image (« image »).
pub fn make_image(plan: &Plan, sectors: u64, cue: &Path, progress: &dyn Fn(&str, u32)) -> Result<Encoding> {
    if cfg!(windows) {
        bail!("err.vcd_windows");
    }
    if plan.videos.is_empty() {
        bail!("err.dvd_nothing");
    }
    if !tools_missing().is_empty() {
        bail!("err.vcd_need_tools");
    }
    let videos: Vec<crate::dvdvideo::Video> = plan.videos.iter().map(|p| crate::dvdvideo::video(Path::new(p))).collect::<Result<_>>()?;
    let secs: Vec<f64> = videos.iter().map(|v| v.seconds).collect();
    let enc = choose(plan.kind, &secs, plan.norm, plan.fill, sectors)?;
    crate::vlog!("vcd", "{:?} {:?}, {} vidéo(s), réglages {enc:?}", plan.kind, plan.norm, videos.len());
    let base = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("tamga");
    std::fs::create_dir_all(&base)?;
    let dir = tempfile::Builder::new().prefix("cd-video-").tempdir_in(&base)?;
    let total: f64 = secs.iter().sum::<f64>().max(0.1);
    let mut done = 0.0;
    let mut files = Vec::new();
    progress("convert", 0);
    for (i, v) in videos.iter().enumerate() {
        let f = dir.path().join(format!("video{:02}.mpg", i + 1));
        encode(v, plan.kind, &enc, plan.norm, &f, &|x| progress("convert", (((done + x * v.seconds) / total) * 100.0).min(99.0) as u32))?;
        done += v.seconds;
        files.push(f);
    }
    progress("convert", 100);
    progress("image", 0);
    // vcdimager travaille dans le dossier provisoire : le chemin de l'image doit être complet.
    let cue = &if cue.is_absolute() { cue.to_path_buf() } else { std::env::current_dir()?.join(cue) };
    let bin = cue.with_extension("bin");
    let label = crate::dvdvideo::volume_label(&plan.title).chars().take(16).collect::<String>();
    let mut c = Command::new("vcdimager");
    c.current_dir(dir.path()).args(["-t", if plan.kind == Kind::Vcd { "vcd2" } else { "svcd" }, "-l", &label, "-c"]).arg(cue).arg("-b").arg(&bin);
    c.args(&files);
    crate::disc::run_lines(c, &mut |l| {
        // « #scan[track-0]: 1234/5678 ( 22%) » et « write: 1234/5678 » : avancement.
        if let Some((a, b)) = l.split_once('/') {
            let num = |s: &str| s.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect::<String>().parse::<f64>().ok();
            let den = b.split_whitespace().next().and_then(|x| x.parse::<f64>().ok());
            if let (Some(a), Some(b)) = (num(a), den) {
                if b > 0.0 {
                    progress("image", (a / b * 100.0).min(99.0) as u32);
                }
            }
        }
    })
    .map_err(|e| anyhow!("err.dvd_image: {}", e.lines().last().unwrap_or("")))?;
    // Le .cue doit nommer le .bin par son seul nom (l'image peut être déplacée).
    let text = std::fs::read_to_string(cue)?;
    let name = bin.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let fixed: String = text.lines().map(|l| if l.trim_start().starts_with("FILE ") { format!("FILE \"{name}\" BINARY") } else { l.to_string() }).collect::<Vec<_>>().join("\n") + "\n";
    std::fs::write(cue, fixed)?;
    progress("image", 100);
    Ok(enc)
}

/// Image du dernier CD vidéo : un essai suivi de la vraie gravure, ou plusieurs copies, ne reconvertissent
/// pas.
struct Made {
    key: (Plan, u64),
    dir: tempfile::TempDir,
    cue: PathBuf,
}

static LAST: std::sync::Mutex<Option<Made>> = std::sync::Mutex::new(None);

/// Grave le CD vidéo (l'image .cue/.bin est faite ou reprise, puis gravée d'un seul coup avec cdrdao).
pub fn burn(id: &str, plan: &Plan, erase: bool, progress: &dyn Fn(&str, u32)) -> Result<()> {
    let media = crate::disc::probe(id)?;
    if media.as_ref().is_some_and(|m| m.family != "cd") {
        bail!("err.vcd_needs_cd");
    }
    let sectors = media.as_ref().and_then(|m| if m.blank { m.free } else { m.capacity.or(m.free) }).map(|b| b / 2048).unwrap_or(CD80);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let key = (plan.clone(), sectors);
    if last.as_ref().is_none_or(|m| m.key != key || !m.cue.is_file()) {
        *last = None;
        let base = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("tamga");
        std::fs::create_dir_all(&base)?;
        let dir = tempfile::Builder::new().prefix("cd-video-image-").tempdir_in(&base)?;
        let cue = dir.path().join("videocd.cue");
        make_image(plan, sectors, &cue, progress)?;
        *last = Some(Made { key, dir, cue });
    }
    let m = last.as_ref().expect("image faite");
    let _ = m.dir.path();
    crate::disc::burn_image_with(id, &m.cue, None, erase, true, progress)
}

pub fn forget() {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices() {
        // VCD : qualité fixe ; 74 minutes tiennent, 90 non.
        let e = choose(Kind::Vcd, &[74.0 * 60.0], Norm::Pal, true, CD80).unwrap();
        assert_eq!((e.width, e.height, e.video_kbps, e.wide), (352, 288, VCD_VIDEO_KBPS, false));
        assert_eq!(choose(Kind::Vcd, &[90.0 * 60.0], Norm::Pal, true, CD80).unwrap_err().to_string(), "err.vcd_too_long");
        // SVCD de 35 minutes : rempli jusqu'à la qualité la plus haute.
        let e = choose(Kind::Svcd, &[35.0 * 60.0], Norm::Pal, true, CD80).unwrap();
        assert_eq!((e.width, e.height), (480, 576));
        assert!(e.at_max && e.video_kbps == MAX_VIDEO_KBPS);
        // SVCD de 60 minutes : la qualité est calculée pour remplir le CD.
        let e = choose(Kind::Svcd, &[3600.0], Norm::Ntsc, true, CD80).unwrap();
        assert!(e.video_kbps > 1500 && e.video_kbps < MAX_VIDEO_KBPS && e.height == 480 && !e.at_max, "{e:?}");
        assert!(e.bytes <= CD80 * 2048, "{} secteurs", e.bytes / 2048);
        // Sans remplir : qualité normale.
        assert_eq!(choose(Kind::Cvd, &[600.0], Norm::Pal, false, CD80).unwrap().video_kbps, NORMAL_VIDEO_KBPS);
        assert_eq!(choose(Kind::Cvd, &[600.0], Norm::Pal, false, CD80).unwrap().width, 352);
        assert!(choose(Kind::Cvd, &[4.0 * 3600.0], Norm::Pal, true, CD80).is_err());
    }

    /// Avec ffmpeg et vcdimager : une vidéo devient un VCD et un SVCD (.cue/.bin) que TAMGA sait lire et graver.
    #[test]
    fn makes_images() {
        if cfg!(windows) || crate::audiocd::tool("ffmpeg").is_none() || crate::distro::which("vcdimager").is_none() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let v = d.path().join("film.mp4");
        assert!(Command::new(crate::audiocd::tool("ffmpeg").unwrap()).args(["-v", "error", "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=30:duration=5", "-f", "lavfi", "-i", "sine=duration=5", "-shortest"]).arg(&v).status().unwrap().success());
        for kind in [Kind::Vcd, Kind::Svcd, Kind::Cvd] {
            let cue = d.path().join(format!("{kind:?}.cue"));
            let plan = Plan { videos: vec![v.to_string_lossy().into()], kind, norm: Norm::Pal, fill: true, title: "Été".into() };
            let enc = make_image(&plan, CD80, &cue, &|_, _| {}).unwrap();
            assert_eq!(enc.width, if kind == Kind::Svcd { 480 } else { 352 });
            let text = std::fs::read_to_string(&cue).unwrap();
            assert!(text.contains(&format!("FILE \"{kind:?}.bin\" BINARY")) && text.contains("MODE2/2352"), "{text}");
            // TAMGA lit l'image comme celles des autres programmes : 2 pistes (le CD et la vidéo).
            let l = crate::discimg::read(&cue).unwrap();
            assert_eq!(l.tracks.len(), 2, "{kind:?}");
        }
    }
}
