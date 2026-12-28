//! Disques de fichiers vidéo : les vidéos converties en fichiers que lisent les lecteurs de salon « DivX »,
//! les télés, les consoles et les ordinateurs, puis gravées sur un disque de données (CD, DVD, Blu-ray).
//!
//! - DivX : AVI, vidéo MPEG-4 (Xvid, marquée DX50 pour les lecteurs), son MP3 ; image jusqu'à 720 × 576
//!   (720 × 480 à 30 images/s), au plus 30 images/s : le profil « Home Theater » des lecteurs de DVD DivX.
//! - MKV H.264, MP4 H.264 : jusqu'à 1920 × 1080 (sans agrandir), son AAC.
//! - MKV HEVC (H.265) : même chose, en plus petit pour la même qualité (lecteurs plus récents).
//!
//! TAMGA choisit tout seul la taille de l'image et la qualité. « Remplir tout le disque » : la qualité qui
//! prend toute la place du disque, jusqu'à la plus haute de la sorte de fichier. Chaque vidéo reçoit une
//! qualité qui suit son nombre de points par seconde (une vidéo de téléphone en 1080p a plus qu'une vieille
//! vidéo en 480p).
//!
//! Les encodeurs viennent de ffmpeg. Fedora et openSUSE livrent un ffmpeg sans H.264 ni HEVC : TAMGA ajoute
//! alors, si l'utilisateur est d'accord, le dépôt RPM Fusion (Fedora) ou Packman (openSUSE) et installe le
//! ffmpeg complet.

use crate::dvdvideo::Video;
use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Un DVD (4,7 Go) : place comptée quand aucun disque n'est mis.
pub const DVD5: u64 = 4_700_372_992;
/// Part de la place gardée pour les vidéos (le reste : système de fichiers, marge).
const MARGIN: f64 = 0.96;
/// Place prise par les conteneurs (AVI, MKV, MP4) en plus de la vidéo et du son.
const CONTAINER: f64 = 1.02;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Divx,
    Mkv,
    Hevc,
    Mp4,
}

impl Kind {
    pub fn ext(self) -> &'static str {
        match self {
            Kind::Divx => "avi",
            Kind::Mkv | Kind::Hevc => "mkv",
            Kind::Mp4 => "mp4",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Kind::Divx => "DivX (AVI)",
            Kind::Mkv => "MKV (H.264)",
            Kind::Hevc => "MKV (HEVC)",
            Kind::Mp4 => "MP4 (H.264)",
        }
    }

    pub fn audio_kbps(self) -> u32 {
        match self {
            Kind::Divx => 160,
            _ => 192,
        }
    }

    /// Qualité en bits par point d'image : normale, la plus haute, la plus basse acceptée.
    fn bpp(self) -> (f64, f64, f64) {
        match self {
            Kind::Divx => (0.22, 0.5, 0.04),
            Kind::Mkv | Kind::Mp4 => (0.08, 0.2, 0.01),
            Kind::Hevc => (0.05, 0.12, 0.006),
        }
    }

    /// Débit vidéo le plus haut (kbit/s). DivX : profil « Home Theater » (4 854 au plus, en moyenne).
    fn max_kbps(self) -> u32 {
        match self {
            Kind::Divx => 4000,
            Kind::Mkv | Kind::Mp4 => 20000,
            Kind::Hevc => 14000,
        }
    }

    /// Encodeurs de ffmpeg nécessaires.
    pub fn encoders(self) -> &'static [&'static str] {
        match self {
            Kind::Divx => &["libmp3lame"],
            Kind::Mkv | Kind::Mp4 => &["libx264", "aac"],
            Kind::Hevc => &["libx265", "aac"],
        }
    }
}

/// Taille et cadence de l'image choisies pour une vidéo.
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Images par seconde après conversion.
    pub fps: f64,
    /// Cadence changée (moitié d'une vidéo à 50 ou 60 images/s).
    pub fps_changed: bool,
}

/// Taille d'image et cadence pour `v` : jamais agrandie, proportions gardées (points carrés).
pub fn picture(kind: Kind, v: &Video) -> Picture {
    let src_fps = if v.fps > 1.0 { v.fps } else { 25.0 };
    let (fps, fps_changed) = match kind {
        Kind::Divx if src_fps > 30.5 => (src_fps / 2.0, true),
        _ if src_fps > 61.0 => (src_fps / 2.0, true),
        _ => (src_fps, false),
    };
    // Taille à l'écran : la hauteur dans le sens où la vidéo se regarde (téléphone tenu debout compris).
    let dar = if v.dar > 0.0 { v.dar } else { v.width as f64 / v.height.max(1) as f64 };
    let turned = (dar < 1.0) != (v.width < v.height) && v.width != v.height;
    let dh = if turned { v.width } else { v.height } as f64;
    let dw = dh * dar;
    let (scale, m, maxw, maxh) = match kind {
        Kind::Divx => {
            let maxh = if fps > 26.0 { 480.0 } else { 576.0 };
            ((720.0 / dw).min(maxh / dh).min(1.0), 16.0, 720.0, maxh)
        }
        _ => {
            let (long, short) = if dw >= dh { (dw, dh) } else { (dh, dw) };
            let s = (1920.0 / long).min(1080.0 / short).min(1.0);
            let (mw, mh) = if dw >= dh { (1920.0, 1080.0) } else { (1080.0, 1920.0) };
            (s, 2.0, mw, mh)
        }
    };
    let fit = |x: f64, max: f64| -> u32 {
        let r = ((x * scale) / m).round() * m;
        let r = if r > max { (max / m).floor() * m } else { r };
        r.max(m) as u32
    };
    Picture { width: fit(dw, maxw), height: fit(dh, maxh), fps, fps_changed }
}

/// Réglages choisis par TAMGA.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Encoding {
    /// Une image et une qualité (kbit/s) par vidéo.
    pub pictures: Vec<Picture>,
    pub video_kbps: Vec<u32>,
    pub audio_kbps: u32,
    /// La plus grande image, et sa qualité (pour l'écran).
    pub width: u32,
    pub height: u32,
    pub kbps: u32,
    /// Taille prévue (octets).
    pub bytes: u64,
    /// La qualité la plus haute est atteinte : les vidéos ne remplissent pas tout le disque.
    pub at_max: bool,
}

/// Choisit la qualité. `capacity` : place du disque (octets). `fill` : remplir tout le disque (sinon
/// qualité normale, moins s'il le faut pour que tout tienne). err.vfile_too_long : même à la qualité la plus
/// basse, les vidéos ne tiennent pas.
pub fn choose(kind: Kind, videos: &[Video], fill: bool, capacity: u64) -> Result<Encoding> {
    if videos.is_empty() {
        bail!("err.dvd_nothing");
    }
    let pictures: Vec<Picture> = videos.iter().map(|v| picture(kind, v)).collect();
    let (normal, best, worst) = kind.bpp();
    // Points d'image par seconde, et plafond de chaque vidéo (kbit/s).
    let rates: Vec<f64> = pictures.iter().map(|p| p.width as f64 * p.height as f64 * p.fps / 1000.0).collect();
    let caps: Vec<f64> = rates.iter().map(|r| (r * best).min(kind.max_kbps() as f64)).collect();
    let kbps_at = |b: f64| -> Vec<f64> { rates.iter().zip(&caps).map(|(r, c)| (r * b).min(*c)).collect() };
    let audio_bits: f64 = videos.iter().map(|v| kind.audio_kbps() as f64 * 1000.0 * v.seconds).sum();
    let bits = |b: f64| -> f64 { (kbps_at(b).iter().zip(videos).map(|(k, v)| k * 1000.0 * v.seconds).sum::<f64>() + audio_bits) * CONTAINER };
    let room = capacity as f64 * MARGIN * 8.0 - 8.0 * 1024.0 * 1024.0 * videos.len() as f64;
    let target = if fill { best } else { normal };
    let (b, at_max) = if bits(target) <= room {
        (target, fill)
    } else {
        let (mut lo, mut hi) = (0.0, target);
        for _ in 0..60 {
            let mid = (lo + hi) / 2.0;
            if bits(mid) <= room {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (lo, false)
    };
    if b < worst {
        bail!("err.vfile_too_long");
    }
    let kbps: Vec<u32> = kbps_at(b).iter().map(|k| (k.floor() as u32).max(64)).collect();
    let big = (0..pictures.len()).max_by_key(|i| pictures[*i].width * pictures[*i].height).unwrap_or(0);
    let bytes = (bits(b) / 8.0) as u64 + 1024 * 1024 * videos.len() as u64;
    Ok(Encoding { width: pictures[big].width, height: pictures[big].height, kbps: kbps[big], pictures, video_kbps: kbps, audio_kbps: kind.audio_kbps(), bytes, at_max })
}

/// Ce que l'utilisateur a choisi.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Plan {
    pub videos: Vec<String>,
    pub kind: Kind,
    #[serde(default = "yes")]
    pub fill: bool,
    #[serde(default)]
    pub title: String,
}

fn yes() -> bool {
    true
}

/* ------------------------------------------------------------------ encodeurs et outils */

/// Encodeurs de ffmpeg présents (« libx264 », « aac »…).
pub fn encoders() -> Vec<String> {
    let Some(ff) = crate::audiocd::tool("ffmpeg") else { return Vec::new() };
    let mut c = Command::new(ff);
    c.args(["-hide_banner", "-encoders"]);
    hide(&mut c);
    let Ok(out) = c.output() else { return Vec::new() };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let flags = w.next()?;
            (flags.len() == 6 && flags.starts_with(['V', 'A', 'S'])).then(|| w.next().map(str::to_string)).flatten()
        })
        .collect()
}

/// Encodeurs qui manquent à ffmpeg pour cette sorte de fichier (les meilleurs : x264, x265…).
pub fn encoders_missing(kind: Kind) -> Vec<&'static str> {
    let have = encoders();
    kind.encoders().iter().copied().filter(|e| !have.iter().any(|h| h == e)).collect()
}

/// Encodeur H.264 à utiliser : x264 (le meilleur), sinon OpenH264 (celui que Fedora et openSUSE livrent :
/// image un peu moins belle pour la même place).
pub fn h264_encoder(have: &[String]) -> Option<&'static str> {
    ["libx264", "libopenh264"].into_iter().find(|e| have.iter().any(|h| h == e))
}

/// Encodeurs qui manquent vraiment (sans lesquels ce format ne se fait pas) : OpenH264 remplace x264.
pub fn encoders_needed(kind: Kind) -> Vec<&'static str> {
    let have = encoders();
    kind.encoders().iter().copied().filter(|e| !have.iter().any(|h| h == e)).filter(|e| !(*e == "libx264" && h264_encoder(&have).is_some())).collect()
}

/// D'où vient le ffmpeg complet sur ce système : « rpmfusion » (Fedora, RHEL…), « packman » (openSUSE), ou
/// rien (le ffmpeg de la distribution est déjà complet : Debian, Ubuntu, Arch…).
pub fn codec_source(sys: &crate::distro::SystemInfo) -> Option<&'static str> {
    let id = sys.id.as_str();
    match sys.family {
        Some(crate::model::Family::Fedora) if matches!(id, "fedora" | "nobara" | "ultramarine" | "rhel" | "centos" | "rocky" | "almalinux" | "ol") => Some("rpmfusion"),
        Some(crate::model::Family::Suse) if matches!(id, "opensuse-tumbleweed" | "opensuse-slowroll" | "opensuse-leap") => Some("packman"),
        _ => None,
    }
}

/// Ce qui manque : « ffmpeg », « rpmfusion » ou « packman » (le ffmpeg complet, d'un autre dépôt : l'écran
/// demande d'abord ; avec « optional », ce format se fait aussi sans, un peu moins beau : OpenH264),
/// « codecs » (encodeurs absents, sans dépôt connu), et l'outil de gravure (Linux).
pub fn tools_missing(kind: Kind, burn: bool) -> Vec<String> {
    let mut out = Vec::new();
    if crate::audiocd::tool("ffmpeg").is_none() || crate::audiocd::tool("ffprobe").is_none() {
        out.push("ffmpeg".to_string());
    } else if !encoders_missing(kind).is_empty() {
        let needed = encoders_needed(kind);
        if cfg!(windows) {
            if !needed.is_empty() {
                out.push("ffmpeg".to_string());
            }
        } else if let Some(src) = codec_source(&crate::distro::SystemInfo::detect()) {
            out.push(src.to_string());
            if needed.is_empty() {
                out.push("optional".to_string());
            }
        } else if !needed.is_empty() {
            out.push("codecs".to_string());
        }
    }
    if burn && !cfg!(windows) {
        out.extend(crate::disc::tools_missing().into_iter().map(String::from));
    }
    out
}

/// Script (administrateur) qui ajoute RPM Fusion ou Packman et installe le ffmpeg complet.
pub fn codec_script(source: &str) -> String {
    let body = match source {
        "rpmfusion" => {
            r#". /etc/os-release
if ! rpm -q rpmfusion-free-release >/dev/null 2>&1; then
  echo "TAMGA: RPM Fusion"
  case "$ID" in
    fedora|nobara|ultramarine)
      dnf install -y "https://mirrors.rpmfusion.org/free/fedora/rpmfusion-free-release-$(rpm -E %fedora).noarch.rpm" ;;
    *)
      dnf install -y epel-release || dnf install -y "https://dl.fedoraproject.org/pub/epel/epel-release-latest-$(rpm -E %rhel).noarch.rpm"
      dnf config-manager --set-enabled crb 2>/dev/null || dnf config-manager setopt crb.enabled=1 2>/dev/null || dnf config-manager --set-enabled powertools 2>/dev/null || true
      dnf install -y "https://mirrors.rpmfusion.org/free/el/rpmfusion-free-release-$(rpm -E %rhel).noarch.rpm" ;;
  esac
fi
echo "TAMGA: ffmpeg"
if rpm -q ffmpeg-free >/dev/null 2>&1; then
  dnf swap -y ffmpeg-free ffmpeg --allowerasing
else
  dnf install -y ffmpeg --allowerasing
fi
"#
        }
        "packman" => {
            r#". /etc/os-release
case "$ID" in
  opensuse-tumbleweed|opensuse-slowroll) R=openSUSE_Tumbleweed ;;
  *) R="openSUSE_Leap_$VERSION_ID" ;;
esac
if ! zypper lr packman >/dev/null 2>&1; then
  echo "TAMGA: Packman"
  zypper --non-interactive addrepo -cfp 90 "https://ftp.fau.de/packman/suse/$R/" packman
fi
zypper --non-interactive --gpg-auto-import-keys refresh
echo "TAMGA: ffmpeg"
zypper --non-interactive install --allow-vendor-change --from packman ffmpeg
zypper --non-interactive dup --from packman --allow-vendor-change
"#
        }
        _ => "exit 3\n",
    };
    format!("#!/bin/sh\n# Script écrit par TAMGA : ffmpeg complet (H.264, HEVC).\nset -e\n{body}")
}

/// Installe seulement ffmpeg (pour lire les vidéos). Linux : gestionnaire de paquets ; Windows : winget.
pub fn install_ffmpeg(sys: &crate::distro::SystemInfo, elevation: crate::install::Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    if crate::audiocd::tool("ffmpeg").is_some() && crate::audiocd::tool("ffprobe").is_some() {
        return Ok(());
    }
    if cfg!(windows) {
        crate::audiocd::install_tools(sys, elevation, on_line)?;
    } else {
        let Some(m) = crate::sysrepo::Manager::detect(sys) else { bail!("err.audio_need_ffmpeg") };
        crate::builddeps::install(&[crate::builddeps::Need::Tool("ffmpeg".into())], m, elevation, on_line)?;
    }
    if crate::audiocd::tool("ffmpeg").is_none() || crate::audiocd::tool("ffprobe").is_none() {
        bail!("err.audio_need_ffmpeg");
    }
    Ok(())
}

/// Installe ce qui manque. Linux : ffmpeg et l'outil de gravure par le gestionnaire de paquets, puis, si
/// des encodeurs manquent, le ffmpeg complet (RPM Fusion ou Packman : l'utilisateur a dit oui avant).
/// Windows : ffmpeg avec winget (le paquet complet s'il manque des encodeurs).
pub fn install_tools(kind: Kind, burn: bool, sys: &crate::distro::SystemInfo, elevation: crate::install::Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    let mut on_line = on_line;
    if crate::audiocd::tool("ffmpeg").is_none() || crate::audiocd::tool("ffprobe").is_none() {
        if cfg!(windows) {
            crate::audiocd::install_tools(sys, elevation, |l| eprintln!("{l}")).map_err(|_| anyhow!("err.audio_need_ffmpeg"))?;
        } else {
            let Some(m) = crate::sysrepo::Manager::detect(sys) else { bail!("err.audio_need_ffmpeg") };
            let mut needs = vec![crate::builddeps::Need::Tool("ffmpeg".into())];
            if burn {
                needs.extend(crate::disc::tools_missing().into_iter().map(|t| crate::builddeps::Need::Tool(t.into())));
            }
            let (tx, rx) = std::sync::mpsc::channel::<String>();
            let r = crate::builddeps::install(&needs, m, elevation, move |l| {
                let _ = tx.send(l);
            });
            for l in rx.try_iter() {
                on_line(l);
            }
            r?;
        }
    } else if burn && !cfg!(windows) && !crate::disc::tools_missing().is_empty() {
        crate::disc::install_tools(sys, elevation, |_| {})?;
    }
    if crate::audiocd::tool("ffmpeg").is_none() {
        bail!("err.audio_need_ffmpeg");
    }
    if encoders_missing(kind).is_empty() || (cfg!(windows) && encoders_needed(kind).is_empty()) {
        return Ok(());
    }
    if cfg!(windows) {
        let mut c = Command::new("winget");
        c.args(["install", "--id", "Gyan.FFmpeg", "-e", "--scope", "user", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"]);
        hide(&mut c);
        let out = c.output()?;
        for l in String::from_utf8_lossy(&out.stdout).lines() {
            let l = l.trim_matches(|c: char| c.is_whitespace() || "-\\|/".contains(c));
            if !l.is_empty() {
                on_line(l.to_string());
            }
        }
    } else {
        let Some(source) = codec_source(sys) else {
            if encoders_needed(kind).is_empty() {
                return Ok(());
            }
            bail!("err.vfile_need_codecs: {}", encoders_missing(kind).join(", "))
        };
        let dir = tempfile::Builder::new().prefix("tamga-codecs-").tempdir()?;
        let script = dir.path().join("codecs.sh");
        std::fs::write(&script, codec_script(source))?;
        let mut argv: Vec<String> = vec!["sh".into(), script.to_string_lossy().into_owned()];
        if !crate::install::is_root() {
            match elevation {
                crate::install::Elevation::Pkexec => {
                    if crate::distro::which("pkexec").is_none() {
                        bail!("err.no_pkexec");
                    }
                    argv.insert(0, "pkexec".into());
                }
                crate::install::Elevation::Sudo => argv.insert(0, "sudo".into()),
            }
        }
        let plan = crate::install::InstallPlan { display: argv.join(" "), argv };
        let code = crate::install::run(&plan, on_line)?;
        // Le dépôt n'a pas pu servir (paquets pas encore à jour…) : OpenH264, s'il est là, fait le H.264.
        if code != 0 && !encoders_needed(kind).is_empty() {
            bail!("err.vfile_codecs_failed: {code}");
        }
        if code != 0 {
            crate::vlog!("fichiers vidéo", "ffmpeg complet non installé ({code}) : H.264 avec OpenH264");
            return Ok(());
        }
    }
    let still = encoders_needed(kind);
    if !still.is_empty() {
        bail!("err.vfile_need_codecs: {}", still.join(", "));
    }
    Ok(())
}

fn hide(c: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let _ = c;
}

/* ------------------------------------------------------------------ conversion */

/// « 30000/1001 » pour 29,97 images/s, « 25 » pour 25…
fn rate(fps: f64) -> String {
    for (n, d) in [(24000u32, 1001u32), (30000, 1001), (60000, 1001)] {
        if (fps - n as f64 / d as f64).abs() < 0.01 {
            return format!("{n}/{d}");
        }
    }
    if (fps - fps.round()).abs() < 0.01 {
        format!("{}", fps.round() as u32)
    } else {
        format!("{fps:.3}")
    }
}

/// Filtre d'image : taille (points carrés), cadence si elle change.
pub fn filter(p: &Picture) -> String {
    let mut f = format!("scale={}:{}:flags=lanczos,setsar=1", p.width, p.height);
    if p.fps_changed {
        f.push_str(&format!(",fps={}", rate(p.fps)));
    }
    f
}

/// Arguments de ffmpeg pour l'encodage (après l'entrée et les « -map »).
pub fn codec_args(kind: Kind, p: &Picture, kbps: u32, have_xvid: bool) -> Vec<String> {
    codec_args_with(kind, p, kbps, have_xvid, "libx264")
}

/// Même chose avec l'encodeur H.264 choisi (« libx264 » ou « libopenh264 »).
pub fn codec_args_with(kind: Kind, p: &Picture, kbps: u32, have_xvid: bool, h264: &str) -> Vec<String> {
    let mut a: Vec<String> = vec!["-vf".into(), filter(p)];
    let k = format!("{kbps}k");
    match kind {
        Kind::Divx => {
            // Lecteurs DivX « Home Theater » : 4 854 kbit/s au plus, tampon de 384 Ko, une image B d'affilée,
            // une image clé au moins toutes les 10 secondes.
            if have_xvid {
                a.extend(["-c:v", "libxvid"].map(String::from));
            } else {
                a.extend(["-c:v", "mpeg4", "-mbd", "rd", "-flags", "+mv4+aic", "-trellis", "2", "-cmp", "2", "-subcmp", "2"].map(String::from));
            }
            a.extend(["-vtag".into(), "DX50".into(), "-b:v".into(), k, "-maxrate".into(), "4854k".into(), "-bufsize".into(), "3145728".into()]);
            a.extend(["-bf", "1", "-g", "240", "-pix_fmt", "yuv420p"].map(String::from));
            a.extend(["-c:a", "libmp3lame", "-b:a", "160k", "-ar", "48000", "-ac", "2"].map(String::from));
        }
        Kind::Mkv | Kind::Mp4 if h264 == "libopenh264" => {
            a.extend(["-c:v", "libopenh264", "-pix_fmt", "yuv420p", "-rc_mode", "bitrate", "-g", "250"].map(String::from));
            a.extend(["-b:v".into(), k, "-maxrate".into(), format!("{}k", kbps * 3 / 2)]);
            a.extend(["-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2"].map(String::from));
            if kind == Kind::Mp4 {
                a.extend(["-movflags", "+faststart"].map(String::from));
            }
        }
        Kind::Mkv | Kind::Mp4 => {
            a.extend(["-c:v", "libx264", "-preset", "medium", "-profile:v", "high", "-pix_fmt", "yuv420p"].map(String::from));
            a.extend(["-b:v".into(), k, "-maxrate".into(), format!("{}k", kbps * 3 / 2), "-bufsize".into(), format!("{}k", kbps * 2)]);
            a.extend(["-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2"].map(String::from));
            if kind == Kind::Mp4 {
                a.extend(["-movflags", "+faststart"].map(String::from));
            }
        }
        Kind::Hevc => {
            a.extend(["-c:v", "libx265", "-preset", "fast", "-pix_fmt", "yuv420p"].map(String::from));
            a.extend(["-b:v".into(), k, "-x265-params".into(), format!("log-level=error:vbv-maxrate={}:vbv-bufsize={}", kbps * 3 / 2, kbps * 2)]);
            a.extend(["-c:a", "aac", "-b:a", "192k", "-ar", "48000", "-ac", "2"].map(String::from));
        }
    }
    a
}

/// Convertit une vidéo (un silence si elle n'a pas de son).
pub fn encode(v: &Video, kind: Kind, p: &Picture, kbps: u32, have_xvid: bool, out: &Path, progress: &dyn Fn(f64)) -> Result<()> {
    encode_with(v, kind, p, kbps, have_xvid, "libx264", out, progress)
}

/// Même chose avec l'encodeur H.264 choisi.
#[allow(clippy::too_many_arguments)]
pub fn encode_with(v: &Video, kind: Kind, p: &Picture, kbps: u32, have_xvid: bool, h264: &str, out: &Path, progress: &dyn Fn(f64)) -> Result<()> {
    let ffmpeg = crate::audiocd::tool("ffmpeg").ok_or_else(|| anyhow!("err.audio_need_ffmpeg"))?;
    let mut c = Command::new(ffmpeg);
    c.args(["-nostdin", "-hide_banner", "-v", "error", "-nostats", "-y", "-i"]).arg(&v.path);
    if v.audio {
        c.args(["-map", "0:v:0", "-map", "0:a:0"]);
    } else {
        c.args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo", "-map", "0:v:0", "-map", "1:a:0", "-shortest"]);
    }
    c.args(["-sn", "-dn", "-map_metadata", "-1", "-map_chapters", "-1"]);
    c.args(codec_args_with(kind, p, kbps, have_xvid, h264));
    let title = if v.title.is_empty() { &v.name } else { &v.title };
    c.arg("-metadata").arg(format!("title={title}"));
    c.args(["-progress", "pipe:2"]).arg(out);
    hide(&mut c);
    crate::disc::run_lines(c, &mut |l| {
        if let Some(us) = l.trim().strip_prefix("out_time_us=").and_then(|x| x.parse::<f64>().ok()) {
            progress((us / 1_000_000.0 / v.seconds.max(0.1)).clamp(0.0, 1.0));
        }
    })
    .map_err(|e| anyhow!("err.dvd_convert: {} — {}", v.path, e.lines().last().unwrap_or("")))?;
    progress(1.0);
    Ok(())
}

/// Nom de fichier sûr pour tous les lecteurs : « 01 Vacances a Metz » (lettres sans accents, chiffres,
/// espaces, tirets).
pub fn file_name(n: usize, title: &str) -> String {
    let mut s = String::new();
    for ch in title.chars() {
        let t: &str = match ch {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => "a",
            'À' | 'Á' | 'Â' | 'Ä' | 'Ã' | 'Å' => "A",
            'ç' => "c",
            'Ç' => "C",
            'è' | 'é' | 'ê' | 'ë' => "e",
            'È' | 'É' | 'Ê' | 'Ë' => "E",
            'ì' | 'í' | 'î' | 'ï' | 'ı' => "i",
            'Ì' | 'Í' | 'Î' | 'Ï' | 'İ' => "I",
            'ñ' => "n",
            'Ñ' => "N",
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'ø' => "o",
            'Ò' | 'Ó' | 'Ô' | 'Ö' | 'Õ' | 'Ø' => "O",
            'ù' | 'ú' | 'û' | 'ü' => "u",
            'Ù' | 'Ú' | 'Û' | 'Ü' => "U",
            'ý' | 'ÿ' => "y",
            'ğ' => "g",
            'Ğ' => "G",
            'ş' => "s",
            'Ş' => "S",
            'œ' => "oe",
            'Œ' => "OE",
            'æ' => "ae",
            'Æ' => "AE",
            'ß' => "ss",
            c if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '(' || c == ')' => {
                s.push(c);
                continue;
            }
            _ => " ",
        };
        s.push_str(t);
    }
    let words: Vec<&str> = s.split_whitespace().collect();
    let mut name: String = words.join(" ").chars().take(56).collect();
    name = name.trim().to_string();
    if name.is_empty() {
        name = "Video".into();
    }
    format!("{n:02} {name}")
}

/// Convertit toutes les vidéos dans `dir` (étape « convert ») ; rend les fichiers faits.
pub fn make_files(plan: &Plan, capacity: u64, dir: &Path, progress: &dyn Fn(&str, u32)) -> Result<(Encoding, Vec<PathBuf>)> {
    if plan.videos.is_empty() {
        bail!("err.dvd_nothing");
    }
    if crate::audiocd::tool("ffmpeg").is_none() {
        bail!("err.audio_need_ffmpeg");
    }
    let missing = encoders_needed(plan.kind);
    if !missing.is_empty() {
        bail!("err.vfile_need_codecs: {}", missing.join(", "));
    }
    let videos: Vec<Video> = plan.videos.iter().map(|p| crate::dvdvideo::video(Path::new(p))).collect::<Result<_>>()?;
    let enc = choose(plan.kind, &videos, plan.fill, capacity)?;
    crate::vlog!("fichiers vidéo", "{:?}, {} vidéo(s), réglages {enc:?}", plan.kind, videos.len());
    if let Some(free) = crate::dvdvideo::free_space(dir) {
        if free < enc.bytes + 100 * 1024 * 1024 {
            bail!("err.dvd_no_space: {}", enc.bytes / 1_000_000 + 100);
        }
    }
    let have = encoders();
    let have_xvid = plan.kind == Kind::Divx && have.iter().any(|e| e == "libxvid");
    let h264 = h264_encoder(&have).unwrap_or("libx264");
    std::fs::create_dir_all(dir)?;
    let total: f64 = videos.iter().map(|v| v.seconds).sum::<f64>().max(0.1);
    let mut done = 0.0;
    let mut files = Vec::new();
    progress("convert", 0);
    for (i, v) in videos.iter().enumerate() {
        let title = if v.title.is_empty() { &v.name } else { &v.title };
        let f = dir.join(format!("{}.{}", file_name(i + 1, title), plan.kind.ext()));
        let part = f.with_extension(format!("part.{}", plan.kind.ext()));
        encode_with(v, plan.kind, &enc.pictures[i], enc.video_kbps[i], have_xvid, h264, &part, &|x| progress("convert", (((done + x * v.seconds) / total) * 100.0).min(99.0) as u32))?;
        std::fs::rename(&part, &f)?;
        done += v.seconds;
        files.push(f);
    }
    progress("convert", 100);
    Ok((enc, files))
}

/// Les vidéos converties de la dernière gravure (gardées pour les copies suivantes).
struct Made {
    key: (Plan, u64),
    dir: tempfile::TempDir,
    files: Vec<PathBuf>,
}

static LAST: std::sync::Mutex<Option<Made>> = std::sync::Mutex::new(None);

/// Grave le disque : les vidéos sont converties (ou reprises), puis gravées en disque de données clôturé.
pub fn burn(id: &str, plan: &Plan, erase: bool, progress: &dyn Fn(&str, u32)) -> Result<()> {
    let media = crate::disc::probe(id)?;
    let capacity = media.as_ref().and_then(|m| if m.blank { m.free } else { m.capacity.or(m.free) }).unwrap_or(DVD5);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let key = (plan.clone(), capacity);
    if last.as_ref().is_none_or(|m| m.key != key || !m.files.iter().all(|f| f.is_file())) {
        *last = None;
        let base = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("tamga");
        std::fs::create_dir_all(&base)?;
        let dir = tempfile::Builder::new().prefix("fichiers-video-").tempdir_in(&base)?;
        let (_, files) = make_files(plan, capacity, dir.path(), progress)?;
        *last = Some(Made { key, dir, files });
    }
    let m = last.as_ref().expect("vidéos faites");
    let _ = m.dir.path();
    let label = if plan.title.trim().is_empty() { "VIDEOS".to_string() } else { plan.title.clone() };
    let way = if erase { crate::disc::Way::Erase } else { crate::disc::Way::New };
    crate::disc::burn_data(id, &m.files, &label, way, true, progress)
}

/// Enregistre seulement les vidéos converties dans un dossier (pour une clé USB, une télé…).
pub fn save(plan: &Plan, capacity: u64, dir: &Path, progress: &dyn Fn(&str, u32)) -> Result<(Encoding, Vec<PathBuf>)> {
    make_files(plan, capacity, dir, progress)
}

/// Oublie les vidéos de la dernière gravure (place libérée).
pub fn forget() {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vid(w: u32, h: u32, dar: f64, fps: f64, seconds: f64) -> Video {
        Video { path: String::new(), name: "film".into(), title: String::new(), seconds, width: w, height: h, dar, audio: true, fps, audios: Vec::new(), subs: Vec::new() }
    }

    #[test]
    fn pictures() {
        // Divx : 720 de large au plus, multiple de 16 ; 50 images/s → 25 ; 30 images/s → 480 de haut au plus.
        let p = picture(Kind::Divx, &vid(1920, 1080, 16.0 / 9.0, 50.0, 60.0));
        assert_eq!((p.width, p.height, p.fps, p.fps_changed), (720, 400, 25.0, true));
        let p = picture(Kind::Divx, &vid(640, 480, 4.0 / 3.0, 29.97, 60.0));
        assert_eq!((p.width, p.height, p.fps_changed), (640, 480, false));
        let p = picture(Kind::Divx, &vid(1440, 1080, 4.0 / 3.0, 29.97, 60.0));
        assert_eq!((p.width, p.height), (640, 480));
        // DVD anamorphique 16:9 : points carrés.
        let p = picture(Kind::Divx, &vid(720, 576, 16.0 / 9.0, 25.0, 60.0));
        assert_eq!((p.width, p.height), (720, 400));
        // Téléphone tenu debout (1920 × 1080 tourné) : debout, sans agrandir.
        let p = picture(Kind::Mkv, &vid(1920, 1080, 9.0 / 16.0, 30.0, 60.0));
        assert_eq!((p.width, p.height), (1080, 1920));
        let p = picture(Kind::Divx, &vid(1920, 1080, 9.0 / 16.0, 30.0, 60.0));
        assert_eq!((p.width, p.height, p.fps_changed), (272, 480, false));
        // 4K → 1920 × 1080 ; 120 images/s → 60.
        let p = picture(Kind::Hevc, &vid(3840, 2160, 16.0 / 9.0, 120.0, 60.0));
        assert_eq!((p.width, p.height, p.fps), (1920, 1080, 60.0));
        // Petite vidéo : pas agrandie.
        let p = picture(Kind::Mp4, &vid(320, 240, 4.0 / 3.0, 15.0, 60.0));
        assert_eq!((p.width, p.height, p.fps), (320, 240, 15.0));
    }

    #[test]
    fn choices() {
        // Un film de 90 minutes en DivX sur un CD (700 Mo) : remplir donne la qualité qui tient.
        let film = vid(1920, 1080, 16.0 / 9.0, 25.0, 5400.0);
        let cd = 737_280_000;
        let e = choose(Kind::Divx, std::slice::from_ref(&film), true, cd).unwrap();
        assert!(!e.at_max);
        assert!(e.bytes <= (cd as f64 * MARGIN) as u64, "{}", e.bytes);
        assert!(e.bytes > (cd as f64 * 0.9) as u64, "{}", e.bytes);
        assert!(e.video_kbps[0] > 800 && e.video_kbps[0] < 1000, "{}", e.video_kbps[0]);
        // Sur un DVD : la qualité la plus haute (plafond du DivX), sans remplir.
        let e = choose(Kind::Divx, std::slice::from_ref(&film), true, DVD5).unwrap();
        assert!(e.at_max);
        assert_eq!(e.video_kbps[0], 3600);
        // Qualité normale : plus petite.
        let n = choose(Kind::Divx, std::slice::from_ref(&film), false, DVD5).unwrap();
        assert!(!n.at_max && n.video_kbps[0] < 1700 && n.video_kbps[0] > 1500, "{}", n.video_kbps[0]);
        // Deux vidéos : la grande reçoit plus.
        let small = vid(640, 480, 4.0 / 3.0, 25.0, 600.0);
        let e = choose(Kind::Mkv, &[film.clone(), small], true, DVD5).unwrap();
        assert!(e.video_kbps[0] > e.video_kbps[1] * 4);
        assert_eq!((e.width, e.height), (1920, 1080));
        assert!(e.bytes <= (DVD5 as f64 * MARGIN) as u64);
        // Trop long : 40 heures sur un CD.
        let long = vid(1920, 1080, 16.0 / 9.0, 25.0, 40.0 * 3600.0);
        assert_eq!(choose(Kind::Mkv, &[long], true, cd).unwrap_err().to_string(), "err.vfile_too_long");
    }

    #[test]
    fn names_and_args() {
        assert_eq!(file_name(1, "Vacances à Metz : été 2026!"), "01 Vacances a Metz ete 2026");
        assert_eq!(file_name(12, "Barış Manço — İstanbul"), "12 Baris Manco Istanbul");
        assert_eq!(file_name(3, "???"), "03 Video");
        assert_eq!(rate(29.97), "30000/1001");
        assert_eq!(rate(25.0), "25");
        let p = Picture { width: 720, height: 400, fps: 25.0, fps_changed: true };
        let a = codec_args(Kind::Divx, &p, 1200, true).join(" ");
        assert!(a.contains("scale=720:400:flags=lanczos,setsar=1,fps=25"), "{a}");
        assert!(a.contains("-c:v libxvid -vtag DX50 -b:v 1200k"), "{a}");
        assert!(a.contains("-c:a libmp3lame"), "{a}");
        assert!(codec_args(Kind::Divx, &p, 1200, false).join(" ").contains("-c:v mpeg4"));
        let a = codec_args(Kind::Mp4, &p, 4000, true).join(" ");
        assert!(a.contains("libx264") && a.contains("+faststart") && a.contains("-maxrate 6000k"), "{a}");
        assert!(codec_args(Kind::Hevc, &p, 2000, true).join(" ").contains("vbv-maxrate=3000"));
        let a = codec_args_with(Kind::Mkv, &p, 3000, true, "libopenh264").join(" ");
        assert!(a.contains("-c:v libopenh264") && a.contains("-b:v 3000k") && !a.contains("libx264"), "{a}");
        assert_eq!(h264_encoder(&["aac".into(), "libopenh264".into()]), Some("libopenh264"));
        assert_eq!(h264_encoder(&["libopenh264".into(), "libx264".into()]), Some("libx264"));
        assert!(codec_script("rpmfusion").contains("dnf swap -y ffmpeg-free ffmpeg --allowerasing"));
        assert!(codec_script("packman").contains("--from packman ffmpeg"));
    }

    #[test]
    fn makes_files() {
        if crate::audiocd::tool("ffmpeg").is_none() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let v = d.path().join("film.mp4");
        assert!(Command::new(crate::audiocd::tool("ffmpeg").unwrap())
            .args(["-v", "error", "-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=50:duration=3", "-f", "lavfi", "-i", "sine=duration=3", "-shortest", "-metadata", "title=Été à Metz"])
            .arg(&v)
            .status()
            .unwrap()
            .success());
        let silent = d.path().join("muet.mp4");
        assert!(Command::new(crate::audiocd::tool("ffmpeg").unwrap()).args(["-v", "error", "-f", "lavfi", "-i", "testsrc=size=320x240:rate=15:duration=2"]).arg(&silent).status().unwrap().success());
        let have = encoders();
        for kind in [Kind::Divx, Kind::Mkv, Kind::Hevc, Kind::Mp4] {
            if kind.encoders().iter().any(|e| !have.iter().any(|h| h == e)) {
                continue;
            }
            let out = d.path().join(format!("{kind:?}"));
            let plan = Plan { videos: vec![v.to_string_lossy().into(), silent.to_string_lossy().into()], kind, fill: false, title: "Essai".into() };
            let (e, files) = make_files(&plan, DVD5, &out, &|_, _| {}).unwrap();
            assert_eq!(files.len(), 2);
            assert_eq!(files[0].file_name().unwrap().to_string_lossy(), format!("01 Ete a Metz.{}", kind.ext()));
            let probe = |f: &Path| String::from_utf8_lossy(&Command::new(crate::audiocd::tool("ffprobe").unwrap()).args(["-v", "error", "-show_entries", "stream=codec_name,codec_tag_string,width,height,avg_frame_rate", "-of", "csv=p=0"]).arg(f).output().unwrap().stdout).to_string();
            let a = probe(&files[0]);
            let b = probe(&files[1]);
            match kind {
                Kind::Divx => {
                    assert!(a.contains("mpeg4,DX50,720,400,25/1"), "{a}");
                    assert!(a.contains("mp3"), "{a}");
                    assert!(b.contains("mpeg4,DX50,320,240,15/1") && b.contains("mp3"), "{b}");
                }
                Kind::Mkv | Kind::Mp4 => {
                    assert!(a.contains("h264") && a.contains("1280,720,50/1") && a.contains("aac"), "{a}");
                    assert!(b.contains("aac"), "{b}");
                }
                Kind::Hevc => assert!(a.contains("hevc") && a.contains("aac"), "{a}"),
            }
            assert!(e.bytes > 0);
        }
    }
}
