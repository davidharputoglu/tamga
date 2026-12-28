//! DVD vidéo : n'importe quelles vidéos deviennent un DVD qui se lit sur un lecteur de salon. ffmpeg les
//! convertit en MPEG-2 (PAL ou NTSC, son AC-3), dvdauthor les range en DVD (dossier VIDEO_TS, chapitres),
//! genisoimage (ou mkisofs) en fait l'image du disque en UDF (ce que lisent les lecteurs de salon), gravée
//! ensuite comme les autres images.
//!
//! TAMGA choisit tout seul la taille de l'image et la qualité. « Remplir tout le disque » (comme DeVeDe)
//! calcule la qualité pour que les vidéos prennent toute la place du DVD, jusqu'à la qualité la plus haute
//! qu'un DVD permet.

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Place d'un DVD simple couche (4,7 Go) quand le disque n'est pas encore là.
pub const DVD5: u64 = 4_700_000_000;
/// Son : AC-3 stéréo, 192 kbit/s.
pub const AUDIO_KBPS: u32 = 192;
/// Image la plus belle qu'un DVD permet (le reste du débit, jusqu'à 9,8 Mbit/s, sert au son et à la marge).
pub const MAX_VIDEO_KBPS: u32 = 8000;
/// Qualité normale (case « Remplir tout le disque » décochée).
pub const NORMAL_VIDEO_KBPS: u32 = 5000;
/// En dessous, l'image serait trop laide : TAMGA dit que c'est trop long pour ce disque.
pub const MIN_VIDEO_KBPS: u32 = 700;
/// Place gardée pour les fichiers du DVD et la marge de la conversion (5 %).
pub const MARGIN: f64 = 0.95;

/// Norme de télévision : PAL (Europe, Afrique, Asie, Océanie…) ou NTSC (Amérique du Nord, Japon…).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Norm {
    #[default]
    Pal,
    Ntsc,
}

impl Norm {
    fn height(self) -> u32 {
        if self == Norm::Pal {
            576
        } else {
            480
        }
    }
    fn fps(self) -> &'static str {
        if self == Norm::Pal {
            "25"
        } else {
            "30000/1001"
        }
    }
    fn name(self) -> &'static str {
        if self == Norm::Pal {
            "pal"
        } else {
            "ntsc"
        }
    }
}

/// Une vidéo lue (ce que ffprobe en dit).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Video {
    pub path: String,
    pub name: String,
    pub title: String,
    pub seconds: f64,
    pub width: u32,
    pub height: u32,
    /// Rapport largeur / hauteur à l'écran (1,78 pour du 16:9).
    pub dar: f64,
    pub audio: bool,
}

/// Fichiers vidéo que TAMGA sait mettre sur un DVD, d'après leur extension.
pub fn is_video(p: &Path) -> bool {
    let e = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    crate::audiocd::VIDEO_EXT.contains(&e.as_str()) || matches!(e.as_str(), "mxf" | "dv" | "rm" | "rmvb" | "y4m" | "m2v" | "h264" | "hevc" | "gif")
}

/// Ce que dit ffprobe (JSON) → vidéo. Erreurs : err.dvd_no_video (pas d'image), err.audio_drm.
pub fn video_from_probe(path: &Path, json: &str) -> Result<Video> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|_| anyhow!("err.dvd_unreadable: {}", path.display()))?;
    let streams = v["streams"].as_array().cloned().unwrap_or_default();
    if streams.iter().any(|s| matches!(s["codec_tag_string"].as_str(), Some("drms" | "drmi" | "drac" | "p608"))) {
        bail!("err.audio_drm: {}", path.display());
    }
    let vs = streams
        .iter()
        .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"].as_i64().unwrap_or(0) == 0)
        .ok_or_else(|| anyhow!("err.dvd_no_video: {}", path.display()))?;
    let num = |x: &serde_json::Value| x.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| x.as_f64());
    let seconds = num(&v["format"]["duration"]).or_else(|| num(&vs["duration"])).filter(|s| *s > 0.0).ok_or_else(|| anyhow!("err.dvd_unreadable: {}", path.display()))?;
    let width = vs["width"].as_u64().unwrap_or(0) as u32;
    let height = vs["height"].as_u64().unwrap_or(0) as u32;
    if width == 0 || height == 0 {
        bail!("err.dvd_unreadable: {}", path.display());
    }
    let ratio = |s: &str| s.split_once(':').and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?))).filter(|(a, b)| *a > 0.0 && *b > 0.0).map(|(a, b)| a / b);
    let sar = vs["sample_aspect_ratio"].as_str().and_then(ratio).unwrap_or(1.0);
    let dar = vs["display_aspect_ratio"].as_str().and_then(ratio).unwrap_or(width as f64 * sar / height as f64);
    // Vidéo tournée (téléphone tenu debout) : largeur et hauteur échangées à l'écran.
    let rotate = vs["side_data_list"].as_array().into_iter().flatten().filter_map(|d| d["rotation"].as_f64()).next().or_else(|| vs["tags"]["rotate"].as_str().and_then(|r| r.parse().ok())).unwrap_or(0.0);
    let dar = if (rotate.abs() - 90.0).abs() < 1.0 || (rotate.abs() - 270.0).abs() < 1.0 { 1.0 / dar } else { dar };
    let tags = &v["format"]["tags"];
    let title = tags.as_object().and_then(|m| m.iter().find(|(k, _)| k.eq_ignore_ascii_case("title"))).and_then(|(_, t)| t.as_str()).map(|t| t.trim().to_string()).unwrap_or_default();
    Ok(Video {
        path: path.to_string_lossy().into_owned(),
        name: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        title,
        seconds,
        width,
        height,
        dar,
        audio: streams.iter().any(|s| s["codec_type"] == "audio"),
    })
}

/// Lit une vidéo.
pub fn video(path: &Path) -> Result<Video> {
    if !path.is_file() {
        bail!("err.disc_missing_file: {}", path.display());
    }
    let probe = crate::audiocd::tool("ffprobe").ok_or_else(|| anyhow!("err.audio_need_ffmpeg"))?;
    let mut c = Command::new(probe);
    c.args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"]).arg(path);
    hide(&mut c);
    let out = c.output()?;
    if !out.status.success() {
        bail!("err.dvd_unreadable: {}", path.display());
    }
    video_from_probe(path, &String::from_utf8_lossy(&out.stdout))
}

#[allow(unused_variables)]
fn hide(c: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
}

/// Réglages de la conversion choisis par TAMGA.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Encoding {
    pub width: u32,
    pub height: u32,
    /// Image large (16:9) ; sinon 4:3.
    pub wide: bool,
    pub video_kbps: u32,
    pub audio_kbps: u32,
    /// Taille prévue (octets).
    pub bytes: u64,
    /// La qualité la plus haute est atteinte : une vidéo courte ne remplit pas tout le disque.
    pub at_max: bool,
}

/// Choisit la taille d'image et la qualité. `fill` : remplir tout le disque (sinon qualité normale,
/// moins si c'est nécessaire pour que tout tienne). Erreur err.dvd_too_long : même à la qualité la plus
/// basse, ça ne tient pas.
pub fn choose(seconds: &[f64], dars: &[f64], norm: Norm, fill: bool, capacity: u64) -> Result<Encoding> {
    let total: f64 = seconds.iter().sum();
    if total <= 0.0 {
        bail!("err.dvd_nothing");
    }
    let room_kbps = (capacity as f64 * MARGIN * 8.0 / 1000.0 / total) - AUDIO_KBPS as f64;
    if room_kbps < MIN_VIDEO_KBPS as f64 {
        bail!("err.dvd_too_long");
    }
    let want = if fill { MAX_VIDEO_KBPS as f64 } else { NORMAL_VIDEO_KBPS as f64 };
    let video_kbps = room_kbps.min(want).floor() as u32;
    let at_max = fill && room_kbps >= MAX_VIDEO_KBPS as f64;
    // Peu de débit : une image plus petite reste plus nette (comme les DVD de longue durée).
    let (width, height) = if video_kbps >= 3000 {
        (720, norm.height())
    } else if video_kbps >= 1800 {
        (352, norm.height())
    } else {
        (352, norm.height() / 2)
    };
    // 16:9 si la plupart des vidéos sont larges ; le 16:9 n'existe qu'en pleine largeur (720).
    let wide_count = dars.iter().filter(|d| **d > 1.55).count();
    let wide = width == 720 && wide_count * 2 >= dars.len().max(1);
    let bytes = (total * (video_kbps + AUDIO_KBPS) as f64 * 1000.0 / 8.0 * 1.03) as u64;
    Ok(Encoding { width, height, wide, video_kbps, audio_kbps: AUDIO_KBPS, bytes, at_max })
}

/// Filtre d'image pour ffmpeg : la vidéo entière dans l'image du DVD (bandes noires s'il faut), à la
/// cadence de la norme.
pub fn filter(dar: f64, enc: &Encoding, norm: Norm) -> String {
    let (w, h) = (enc.width as f64, enc.height as f64);
    let target = if enc.wide { 16.0 / 9.0 } else { 4.0 / 3.0 };
    let even = |x: f64| ((x / 2.0).round() as u32 * 2).max(2);
    let (aw, ah) = if dar > target { (enc.width, even(h * target / dar)) } else { (even(w * dar / target), enc.height) };
    // Forme d'un point de l'image (SAR) : rapport d'écran × hauteur / largeur, en fraction.
    let (num, den) = sar(target, enc.width, enc.height);
    format!("fps={},scale={aw}:{ah}:flags=lanczos,pad={}:{}:(ow-iw)/2:(oh-ih)/2:black,setsar={num}/{den},format=yuv420p", norm.fps(), enc.width, enc.height)
}

fn sar(dar: f64, w: u32, h: u32) -> (u64, u64) {
    let (dn, dd) = if dar > 1.5 { (16u64, 9u64) } else { (4, 3) };
    let (mut n, mut d) = (dn * h as u64, dd * w as u64);
    let g = gcd(n, d);
    n /= g;
    d /= g;
    (n, d)
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 {
        a
    } else {
        gcd(b, a % b)
    }
}

/// Convertit une vidéo pour le DVD (MPEG-2, son AC-3 ; un silence si la vidéo n'a pas de son).
pub fn encode(v: &Video, enc: &Encoding, norm: Norm, out: &Path, progress: &dyn Fn(f64)) -> Result<()> {
    let ffmpeg = crate::audiocd::tool("ffmpeg").ok_or_else(|| anyhow!("err.audio_need_ffmpeg"))?;
    let mut c = Command::new(ffmpeg);
    c.args(["-nostdin", "-hide_banner", "-v", "error", "-nostats", "-y", "-i"]).arg(&v.path);
    if v.audio {
        c.args(["-map", "0:v:0", "-map", "0:a:0"]);
    } else {
        c.args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo", "-map", "0:v:0", "-map", "1:a:0", "-shortest"]);
    }
    c.args(["-sn", "-dn", "-vf", &filter(v.dar, enc, norm)]);
    c.args(["-target", if norm == Norm::Pal { "pal-dvd" } else { "ntsc-dvd" }]);
    c.arg("-s").arg(format!("{}x{}", enc.width, enc.height));
    c.args(["-aspect", if enc.wide { "16:9" } else { "4:3" }]);
    c.arg("-b:v").arg(format!("{}k", enc.video_kbps));
    c.args(["-maxrate", "9000k", "-bufsize", "1835k"]);
    c.args(["-c:a", "ac3", "-ar", "48000", "-ac", "2"]).arg("-b:a").arg(format!("{}k", enc.audio_kbps));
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

/// « 0,5:00,10:00 » : un chapitre au début, puis toutes les `every` minutes (0 : seulement au début).
pub fn chapters(seconds: f64, every: u32) -> String {
    let mut v = vec!["0".to_string()];
    if every > 0 {
        let mut t = every as u64 * 60;
        while (t as f64) < seconds - 30.0 {
            v.push(format!("{}:{:02}:{:02}", t / 3600, t / 60 % 60, t % 60));
            t += every as u64 * 60;
        }
    }
    v.join(",")
}

/// Le fichier XML de dvdauthor : un titre qui enchaîne toutes les vidéos, un chapitre au début de chacune.
pub fn author_xml(files: &[(String, f64)], enc: &Encoding, norm: Norm, every: u32) -> String {
    let mut x = String::from("<dvdauthor dest=\"DVD\">\n  <vmgm />\n  <titleset>\n    <titles>\n");
    x += &format!("      <video format=\"{}\" aspect=\"{}\"{} />\n", norm.name(), if enc.wide { "16:9" } else { "4:3" }, if enc.wide { " widescreen=\"nopanscan\"" } else { "" });
    x += "      <audio format=\"ac3\" channels=\"2\" />\n      <pgc>\n";
    for (f, secs) in files {
        x += &format!("        <vob file=\"{f}\" chapters=\"{}\" />\n", chapters(*secs, every));
    }
    x += "      </pgc>\n    </titles>\n  </titleset>\n</dvdauthor>\n";
    x
}

/// Nom du disque (ISO 9660 pour DVD vidéo) : lettres majuscules sans accent, chiffres, « _ », 32 au plus.
pub fn volume_label(text: &str) -> String {
    let mut out = String::new();
    for ch in text.chars() {
        let c = match ch {
            'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' | 'À' | 'Â' | 'Ä' | 'Á' => 'A',
            'ç' | 'Ç' => 'C',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'E',
            'î' | 'ï' | 'í' | 'ı' | 'İ' | 'Î' | 'Ï' => 'I',
            'ô' | 'ö' | 'ó' | 'õ' | 'Ô' | 'Ö' => 'O',
            'ù' | 'û' | 'ü' | 'ú' | 'Ù' | 'Û' | 'Ü' => 'U',
            'ş' | 'Ş' => 'S',
            'ğ' | 'Ğ' => 'G',
            'ñ' | 'Ñ' => 'N',
            c if c.is_ascii_alphanumeric() => c.to_ascii_uppercase(),
            _ => '_',
        };
        if !(c == '_' && out.ends_with('_')) {
            out.push(c);
        }
    }
    let out: String = out.trim_matches('_').chars().take(32).collect();
    if out.is_empty() {
        "DVD_VIDEO".into()
    } else {
        out
    }
}

/// Ce qu'il faut faire : les vidéos dans l'ordre, la norme, remplir le disque ou non, les chapitres.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Plan {
    pub videos: Vec<String>,
    #[serde(default)]
    pub norm: Norm,
    #[serde(default = "yes")]
    pub fill: bool,
    /// Un chapitre toutes les … minutes (0 : un par vidéo seulement).
    #[serde(default = "five")]
    pub chapters: u32,
    #[serde(default)]
    pub title: String,
}

fn yes() -> bool {
    true
}

fn five() -> u32 {
    5
}

/// Le programme qui fait l'image UDF d'un DVD vidéo : genisoimage (cdrkit) ou mkisofs (cdrtools).
fn mkisofs() -> Option<String> {
    crate::distro::which("genisoimage").or_else(|| crate::distro::which("mkisofs"))
}

/// Outils qui manquent : ffmpeg (et ffprobe), dvdauthor, genisoimage, xorriso (Linux).
pub fn tools_missing() -> Vec<&'static str> {
    let mut v = Vec::new();
    if crate::audiocd::tool("ffmpeg").is_none() || crate::audiocd::tool("ffprobe").is_none() {
        v.push("ffmpeg");
    }
    if cfg!(windows) {
        v.push("dvdauthor");
        return v;
    }
    if crate::distro::which("dvdauthor").is_none() {
        v.push("dvdauthor");
    }
    if mkisofs().is_none() {
        v.push("genisoimage");
    }
    if crate::distro::which("xorriso").is_none() {
        v.push("xorriso");
    }
    v
}

/// Installe ce qui manque (Linux : gestionnaire de paquets, un mot de passe).
pub fn install_tools(sys: &crate::distro::SystemInfo, elevation: crate::install::Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    if cfg!(windows) {
        bail!("err.dvd_windows");
    }
    let missing = tools_missing();
    if missing.is_empty() {
        return Ok(());
    }
    let Some(m) = crate::sysrepo::Manager::detect(sys) else { bail!("err.dvd_need_tools") };
    let needs: Vec<crate::builddeps::Need> = missing.iter().map(|t| crate::builddeps::Need::Tool(t.to_string())).collect();
    crate::builddeps::install(&needs, m, elevation, on_line)?;
    if !tools_missing().is_empty() {
        bail!("err.dvd_need_tools");
    }
    Ok(())
}

/// Fait l'image du DVD (.iso) : conversion (étape « convert »), rangement (« author »), image (« image »).
/// `capacity` : place du disque (octets).
pub fn make_iso(plan: &Plan, capacity: u64, iso: &Path, progress: &dyn Fn(&str, u32)) -> Result<Encoding> {
    if cfg!(windows) {
        bail!("err.dvd_windows");
    }
    if plan.videos.is_empty() {
        bail!("err.dvd_nothing");
    }
    let missing = tools_missing();
    if !missing.is_empty() {
        bail!("err.dvd_need_tools");
    }
    let videos: Vec<Video> = plan.videos.iter().map(|p| video(Path::new(p))).collect::<Result<_>>()?;
    let secs: Vec<f64> = videos.iter().map(|v| v.seconds).collect();
    let dars: Vec<f64> = videos.iter().map(|v| v.dar).collect();
    let enc = choose(&secs, &dars, plan.norm, plan.fill, capacity)?;
    crate::vlog!("dvd", "{} vidéo(s), {:.0} s, {:?}, réglages {enc:?}", videos.len(), secs.iter().sum::<f64>(), plan.norm);
    // Place : les vidéos converties, puis le DVD rangé (les vidéos converties sont alors effacées), puis
    // l'image (le DVD rangé est effacé ensuite).
    let base = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("tamga");
    std::fs::create_dir_all(&base)?;
    let need = enc.bytes * 2 + 200 * 1024 * 1024;
    if let Some(free) = free_space(&base) {
        if free < need {
            bail!("err.dvd_space: {} Go", need.div_ceil(1_000_000_000));
        }
    }
    let dir = tempfile::Builder::new().prefix("dvd-video-").tempdir_in(&base)?;
    let total: f64 = secs.iter().sum::<f64>().max(0.1);
    let mut done = 0.0;
    let mut files = Vec::new();
    progress("convert", 0);
    for (i, v) in videos.iter().enumerate() {
        let name = format!("video{:02}.mpg", i + 1);
        encode(v, &enc, plan.norm, &dir.path().join(&name), &|f| progress("convert", (((done + f * v.seconds) / total) * 100.0).min(99.0) as u32))?;
        done += v.seconds;
        files.push((name, v.seconds));
    }
    progress("convert", 100);
    progress("author", 0);
    std::fs::write(dir.path().join("dvd.xml"), author_xml(&files, &enc, plan.norm, plan.chapters))?;
    let mut c = Command::new("dvdauthor");
    c.current_dir(dir.path()).env("VIDEO_FORMAT", if plan.norm == Norm::Pal { "PAL" } else { "NTSC" }).args(["-x", "dvd.xml"]);
    crate::disc::run_lines(c, &mut |_| {}).map_err(|e| anyhow!("err.dvd_author: {}", e.lines().filter(|l| l.contains("ERR")).last().unwrap_or("")))?;
    for (f, _) in &files {
        let _ = std::fs::remove_file(dir.path().join(f));
    }
    progress("author", 100);
    progress("image", 0);
    let label = volume_label(&plan.title);
    let tmp = iso.with_extension("iso.part");
    let mut c = Command::new(mkisofs().ok_or_else(|| anyhow!("err.dvd_need_tools"))?);
    c.args(["-dvd-video", "-udf", "-V", &label, "-o"]).arg(&tmp).arg(dir.path().join("DVD"));
    // « 45.12% done, estimate finish … »
    crate::disc::run_lines(c, &mut |l| {
        if let Some(p) = l.split_once("% done").and_then(|(a, _)| a.trim().parse::<f64>().ok()) {
            progress("image", p.min(99.0) as u32);
        }
    })
    .map_err(|e| anyhow!("err.dvd_image: {}", e.lines().last().unwrap_or("")))?;
    std::fs::rename(&tmp, iso)?;
    progress("image", 100);
    Ok(enc)
}

/// Place libre (octets) là où est `p` (Linux : df).
fn free_space(p: &Path) -> Option<u64> {
    let o = Command::new("df").args(["-P", "-B1"]).arg(p).output().ok()?;
    String::from_utf8_lossy(&o.stdout).lines().nth(1)?.split_whitespace().nth(3)?.parse().ok()
}

/// Image du dernier DVD : un essai suivi de la vraie gravure, ou plusieurs copies, ne reconvertissent pas.
struct Made {
    key: (Plan, u64),
    dir: tempfile::TempDir,
    iso: PathBuf,
}

static LAST: std::sync::Mutex<Option<Made>> = std::sync::Mutex::new(None);

/// Grave le DVD vidéo : l'image est faite (ou reprise), puis gravée comme une image .iso.
pub fn burn(id: &str, plan: &Plan, erase: bool, progress: &dyn Fn(&str, u32)) -> Result<()> {
    let media = crate::disc::probe(id)?;
    let capacity = media.as_ref().and_then(|m| if m.blank { m.free } else { m.capacity.or(m.free) }).unwrap_or(DVD5);
    if media.as_ref().is_some_and(|m| m.family == "cd") {
        bail!("err.dvd_needs_dvd");
    }
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let key = (plan.clone(), capacity);
    if last.as_ref().is_none_or(|m| m.key != key || !m.iso.is_file()) {
        *last = None;
        let base = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("tamga");
        std::fs::create_dir_all(&base)?;
        let dir = tempfile::Builder::new().prefix("dvd-image-").tempdir_in(&base)?;
        let iso = dir.path().join("dvd.iso");
        make_iso(plan, capacity, &iso, progress)?;
        *last = Some(Made { key, dir, iso });
    }
    let m = last.as_ref().expect("image faite");
    let _ = m.dir.path();
    crate::disc::burn_iso(id, &m.iso, erase, true, progress)
}

/// Vidéos choisies : un dossier donne ses vidéos dans l'ordre des noms (sous-dossiers compris).
pub fn expand(paths: &[PathBuf]) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default());
        for p in entries {
            if p.is_dir() && depth < 3 {
                walk(&p, out, depth + 1);
            } else if p.is_file() && is_video(&p) {
                out.push(p);
            }
        }
    }
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            walk(p, &mut out, 0);
        } else {
            out.push(p.clone());
        }
    }
    out
}

/// Fait seulement l'image .iso (à graver plus tard, ou pour un lecteur sur l'ordinateur).
pub fn save_iso(plan: &Plan, capacity: u64, out: &Path, progress: &dyn Fn(&str, u32)) -> Result<Encoding> {
    make_iso(plan, capacity, out, progress)
}

/// Oublie l'image du dernier DVD (place libérée).
pub fn forget() {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices() {
        // 1 h 30 de film large : la qualité la plus haute ne remplit pas tout à fait… mais presque.
        let e = choose(&[5400.0], &[1.78], Norm::Pal, true, DVD5).unwrap();
        assert_eq!((e.width, e.height, e.wide), (720, 576, true));
        assert_eq!(e.video_kbps, 6422);
        assert!(!e.at_max && e.bytes < DVD5);
        // 20 minutes : qualité la plus haute, le disque n'est pas rempli.
        let e = choose(&[1200.0], &[1.33], Norm::Pal, true, DVD5).unwrap();
        assert!(e.at_max && e.video_kbps == MAX_VIDEO_KBPS && !e.wide);
        // Case décochée : qualité normale.
        assert_eq!(choose(&[1200.0], &[1.78], Norm::Ntsc, false, DVD5).unwrap().video_kbps, NORMAL_VIDEO_KBPS);
        // 4 h : image plus petite (demi-largeur), en 4:3.
        let e = choose(&[7200.0, 7200.0], &[1.78, 1.78], Norm::Pal, true, DVD5).unwrap();
        assert_eq!((e.width, e.height, e.wide), (352, 576, false));
        // 9 h : petite image.
        let e = choose(&[32400.0], &[1.78], Norm::Ntsc, true, DVD5).unwrap();
        assert_eq!((e.width, e.height), (352, 240));
        // 20 h : trop long.
        assert_eq!(choose(&[72000.0], &[1.78], Norm::Pal, true, DVD5).unwrap_err().to_string(), "err.dvd_too_long");
        assert!(choose(&[], &[], Norm::Pal, true, DVD5).is_err());
    }

    #[test]
    fn filters_and_texts() {
        let wide = Encoding { width: 720, height: 576, wide: true, video_kbps: 6000, audio_kbps: 192, bytes: 0, at_max: false };
        // Film 2,35:1 dans du 16:9 : bandes en haut et en bas.
        assert_eq!(filter(2.35, &wide, Norm::Pal), "fps=25,scale=720:436:flags=lanczos,pad=720:576:(ow-iw)/2:(oh-ih)/2:black,setsar=64/45,format=yuv420p");
        // Vidéo de téléphone debout (9:16) : bandes sur les côtés.
        assert!(filter(9.0 / 16.0, &wide, Norm::Pal).starts_with("fps=25,scale=228:576"));
        let ntsc43 = Encoding { width: 720, height: 480, wide: false, ..wide.clone() };
        assert!(filter(4.0 / 3.0, &ntsc43, Norm::Ntsc).contains("scale=720:480") && filter(4.0 / 3.0, &ntsc43, Norm::Ntsc).contains("setsar=8/9"));
        assert!(filter(1.33, &Encoding { width: 352, height: 576, wide: false, ..wide.clone() }, Norm::Pal).contains("setsar=24/11"));
        assert_eq!(chapters(600.0, 5), "0,0:05:00");
        assert_eq!(chapters(615.0, 5), "0,0:05:00");
        assert_eq!(chapters(700.0, 5), "0,0:05:00,0:10:00");
        assert_eq!(chapters(4000.0, 0), "0");
        assert_eq!(chapters(7300.0, 60), "0,1:00:00,2:00:00");
        let x = author_xml(&[("video01.mpg".into(), 700.0), ("video02.mpg".into(), 100.0)], &wide, Norm::Pal, 5);
        assert!(x.contains("<video format=\"pal\" aspect=\"16:9\" widescreen=\"nopanscan\" />"), "{x}");
        assert!(x.contains("<vob file=\"video01.mpg\" chapters=\"0,0:05:00,0:10:00\" />") && x.contains("<vob file=\"video02.mpg\" chapters=\"0\" />"));
        assert_eq!(volume_label("Vacances d'été à Metz 2026 — Barış"), "VACANCES_D_ETE_A_METZ_2026_BARIS");
        assert_eq!(volume_label("日本"), "DVD_VIDEO");
        let p = r#"{"streams":[{"codec_type":"video","width":1920,"height":1080,"sample_aspect_ratio":"1:1","display_aspect_ratio":"16:9"},{"codec_type":"audio"}],"format":{"duration":"61.5","tags":{"title":"Noël"}}}"#;
        let v = video_from_probe(Path::new("/v/noel.mkv"), p).unwrap();
        assert!((v.dar - 16.0 / 9.0).abs() < 1e-9 && v.audio && v.title == "Noël" && v.seconds == 61.5);
        let tel = r#"{"streams":[{"codec_type":"video","width":1920,"height":1080,"side_data_list":[{"rotation":-90}]}],"format":{"duration":"10"}}"#;
        let v = video_from_probe(Path::new("/v/tel.mp4"), tel).unwrap();
        assert!(v.dar < 1.0 && !v.audio);
        let son = r#"{"streams":[{"codec_type":"audio"},{"codec_type":"video","disposition":{"attached_pic":1},"width":500,"height":500}],"format":{"duration":"200"}}"#;
        assert!(video_from_probe(Path::new("/m/a.mp3"), son).unwrap_err().to_string().starts_with("err.dvd_no_video"));
    }

    /// Avec ffmpeg, dvdauthor et xorriso : deux petites vidéos (une large avec son, une 4:3 sans son)
    /// deviennent une image de DVD vidéo PAL (VIDEO_TS, chapitres).
    #[test]
    fn makes_dvd_image() {
        if cfg!(windows) || !tools_missing().is_empty() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let ff = crate::audiocd::tool("ffmpeg").unwrap();
        let a = d.path().join("vacances.mkv");
        let b = d.path().join("vieux film.avi");
        assert!(Command::new(&ff).args(["-v", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=30:duration=6", "-f", "lavfi", "-i", "sine=duration=6", "-shortest"]).arg(&a).status().unwrap().success());
        assert!(Command::new(&ff).args(["-v", "error", "-f", "lavfi", "-i", "testsrc=size=320x240:rate=15:duration=4"]).arg(&b).status().unwrap().success());
        let plan = Plan { videos: vec![a.to_string_lossy().into(), b.to_string_lossy().into()], norm: Norm::Pal, fill: true, chapters: 5, title: "Été 2026".into() };
        let iso = d.path().join("dvd.iso");
        let seen = std::sync::Mutex::new(Vec::new());
        let enc = make_iso(&plan, DVD5, &iso, &|s, p| seen.lock().unwrap().push((s.to_string(), p))).unwrap();
        assert!(enc.wide && enc.at_max && enc.width == 720);
        let stages: Vec<String> = seen.lock().unwrap().iter().map(|(s, _)| s.clone()).collect();
        assert!(stages.contains(&"convert".into()) && stages.contains(&"author".into()) && stages.contains(&"image".into()));
        // L'image contient un vrai DVD vidéo, en UDF (ce que lisent les lecteurs de salon).
        let o = Command::new("xorriso").args(["-indev"]).arg(&iso).args(["-find", "/VIDEO_TS", "-type", "f"]).output().unwrap();
        let list = String::from_utf8_lossy(&o.stdout);
        for f in ["VIDEO_TS.IFO", "VIDEO_TS.BUP", "VTS_01_0.IFO", "VTS_01_1.VOB"] {
            assert!(list.contains(f), "{f} : {list}");
        }
        let o = Command::new("xorriso").args(["-indev"]).arg(&iso).args(["-pvd_info"]).output().unwrap();
        assert!(String::from_utf8_lossy(&o.stdout).contains("ETE_2026"));
        let bytes = std::fs::read(&iso).unwrap();
        assert!(bytes.windows(5).any(|w| w == b"NSR02"), "pas d'UDF");
        assert!(bytes.windows(12).any(|w| w == b"DVDVIDEO-VTS"), "pas de fichier de titre (IFO)");
        // La vidéo du DVD, relue : MPEG-2 720 × 576, son AC-3, les deux vidéos bout à bout (10 s).
        let vob = d.path().join("VTS_01_1.VOB");
        let ok = Command::new("xorriso").args(["-osirrox", "on", "-indev"]).arg(&iso).args(["-extract", "/VIDEO_TS/VTS_01_1.VOB"]).arg(&vob).output().unwrap();
        assert!(ok.status.success());
        let probe = Command::new(crate::audiocd::tool("ffprobe").unwrap()).args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"]).arg(&vob).output().unwrap();
        let j: serde_json::Value = serde_json::from_slice(&probe.stdout).unwrap();
        let s = j["streams"].as_array().unwrap();
        assert!(s.iter().any(|x| x["codec_name"] == "mpeg2video" && x["width"] == 720 && x["height"] == 576 && x["display_aspect_ratio"] == "16:9"), "{j}");
        assert!(s.iter().any(|x| x["codec_name"] == "ac3"), "{j}");
        // Chaque vidéo garde ses propres horloges : on compte les images (25 par seconde).
        let count = Command::new(crate::audiocd::tool("ffprobe").unwrap()).args(["-v", "error", "-count_packets", "-select_streams", "v:0", "-show_entries", "stream=nb_read_packets", "-of", "csv=p=0"]).arg(&vob).output().unwrap();
        let frames: i64 = String::from_utf8_lossy(&count.stdout).trim().trim_end_matches(',').parse().unwrap();
        assert!((frames - 250).abs() <= 4, "{frames} images");
    }
}
