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
#[derive(Clone, Debug, Serialize, serde::Deserialize, PartialEq)]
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
    /// Images par seconde (0 : inconnu).
    #[serde(default)]
    pub fps: f64,
    /// Pistes de son (langues).
    #[serde(default)]
    pub audios: Vec<Track>,
    /// Sous-titres en texte : ceux de la vidéo, puis les fichiers à côté d'elle (« film.fr.srt »…).
    #[serde(default)]
    pub subs: Vec<Track>,
}

/// Une piste de son ou de sous-titres d'une vidéo.
#[derive(Clone, Debug, Default, Serialize, serde::Deserialize, PartialEq)]
pub struct Track {
    /// Langue (deux lettres : « fr », « en »… ; vide : inconnue).
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub title: String,
    /// Numéro de la piste dans la vidéo, parmi celles de son genre.
    #[serde(default)]
    pub stream: usize,
    /// Fichier de sous-titres (sinon : dans la vidéo).
    #[serde(default)]
    pub file: Option<String>,
}

/// Langue à deux lettres (pour le DVD) d'après un code à trois lettres, un nom ou deux lettres ; vide si
/// inconnue.
pub fn lang_code(text: &str) -> String {
    let t = text.trim().to_lowercase();
    let code = match t.as_str() {
        "fre" | "fra" | "french" | "français" | "francais" => "fr",
        "eng" | "english" | "anglais" => "en",
        "tur" | "turkish" | "türkçe" | "turkce" | "turc" => "tr",
        "ara" | "arabic" | "arabe" => "ar",
        "ger" | "deu" | "german" | "deutsch" | "allemand" => "de",
        "spa" | "spanish" | "español" | "espanol" | "espagnol" => "es",
        "ita" | "italian" | "italiano" | "italien" => "it",
        "por" | "portuguese" | "português" | "portugais" => "pt",
        "dut" | "nld" | "dutch" | "nederlands" | "néerlandais" => "nl",
        "rus" | "russian" | "russe" => "ru",
        "jpn" | "japanese" | "japonais" => "ja",
        "chi" | "zho" | "chinese" | "chinois" => "zh",
        "kor" | "korean" | "coréen" => "ko",
        "pol" | "polish" | "polonais" => "pl",
        "gre" | "ell" | "greek" | "grec" => "el",
        "swe" | "swedish" | "suédois" => "sv",
        "dan" | "danish" | "danois" => "da",
        "nor" | "nob" | "norwegian" | "norvégien" => "no",
        "fin" | "finnish" | "finnois" => "fi",
        "heb" | "hebrew" | "hébreu" => "he",
        "hin" | "hindi" => "hi",
        "per" | "fas" | "persian" | "persan" => "fa",
        "kur" | "kurdish" | "kurde" => "ku",
        "aze" | "azerbaijani" | "azéri" => "az",
        "rum" | "ron" | "romanian" | "roumain" => "ro",
        "hun" | "hungarian" | "hongrois" => "hu",
        "cze" | "ces" | "czech" | "tchèque" => "cs",
        "ukr" | "ukrainian" | "ukrainien" => "uk",
        "bul" | "bulgarian" | "bulgare" => "bg",
        "srp" | "serbian" | "serbe" => "sr",
        "hrv" | "croatian" | "croate" => "hr",
        "bos" | "bosnian" | "bosniaque" => "bs",
        "alb" | "sqi" | "albanian" | "albanais" => "sq",
        "arm" | "hye" | "armenian" | "arménien" => "hy",
        "geo" | "kat" | "georgian" | "géorgien" => "ka",
        "vie" | "vietnamese" | "vietnamien" => "vi",
        "tha" | "thai" | "thaï" => "th",
        "ind" | "indonesian" | "indonésien" => "id",
        "cat" | "catalan" => "ca",
        "baq" | "eus" | "basque" => "eu",
        "bre" | "breton" => "br",
        "cor" | "corse" | "corsican" | "cos" => "co",
        "lat" | "latin" => "la",
        _ if t.len() == 2 && t.chars().all(|c| c.is_ascii_lowercase()) => return t,
        _ => "",
    };
    code.to_string()
}

/// Sous-titres en texte que TAMGA sait dessiner sur le DVD.
pub const TEXT_SUBS: &[&str] = &["subrip", "srt", "ass", "ssa", "mov_text", "webvtt", "text"];
/// Fichiers de sous-titres reconnus à côté d'une vidéo.
pub const SUB_EXT: &[&str] = &["srt", "ass", "ssa", "vtt"];

/// Fichiers de sous-titres posés à côté de la vidéo et qui portent son nom (« film.srt », « film.fr.srt »,
/// « film.English.srt »…), dans l'ordre des noms.
pub fn side_subs(video: &Path) -> Vec<Track> {
    let (Some(dir), Some(stem)) = (video.parent(), video.file_stem().map(|s| s.to_string_lossy().to_lowercase())) else { return Vec::new() };
    let Ok(rd) = std::fs::read_dir(if dir.as_os_str().is_empty() { Path::new(".") } else { dir }) else { return Vec::new() };
    let mut files: Vec<PathBuf> = rd
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().map(|e| SUB_EXT.contains(&e.to_string_lossy().to_lowercase().as_str())).unwrap_or(false))
        .filter(|p| p.file_stem().map(|s| { let s = s.to_string_lossy().to_lowercase(); s == stem || s.starts_with(&format!("{stem}.")) }).unwrap_or(false))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let s = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let lang = s.rsplit('.').next().filter(|_| s.contains('.')).map(lang_code).unwrap_or_default();
            Track { lang, title: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), stream: 0, file: Some(p.to_string_lossy().into_owned()) }
        })
        .collect()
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
        audios: streams
            .iter()
            .filter(|s| s["codec_type"] == "audio")
            .enumerate()
            .map(|(k, s)| Track { lang: s["tags"]["language"].as_str().map(lang_code).unwrap_or_default(), title: s["tags"]["title"].as_str().unwrap_or("").trim().to_string(), stream: k, file: None })
            .collect(),
        subs: streams
            .iter()
            .filter(|s| s["codec_type"] == "subtitle")
            .enumerate()
            .filter(|(_, s)| s["codec_name"].as_str().is_some_and(|c| TEXT_SUBS.contains(&c)))
            .map(|(k, s)| Track { lang: s["tags"]["language"].as_str().map(lang_code).unwrap_or_default(), title: s["tags"]["title"].as_str().unwrap_or("").trim().to_string(), stream: k, file: None })
            .collect(),
        fps: ["avg_frame_rate", "r_frame_rate"]
            .iter()
            .filter_map(|k| vs[*k].as_str())
            .filter_map(|r| r.split_once('/').and_then(|(a, b)| Some((a.parse::<f64>().ok()?, b.parse::<f64>().ok()?))))
            .filter(|(a, b)| *a > 0.0 && *b > 0.0 && a / b < 1000.0)
            .map(|(a, b)| a / b)
            .next()
            .unwrap_or(0.0),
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
    let mut v = video_from_probe(path, &String::from_utf8_lossy(&out.stdout))?;
    v.subs.extend(side_subs(path));
    Ok(v)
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
    choose_with(seconds, dars, norm, fill, capacity, 1, 0)
}

/// Comme `choose`, avec `audios` pistes de son et `subs` pistes de sous-titres (place et débit comptés : un
/// DVD lit au plus 9,8 Mbit/s en tout).
pub fn choose_with(seconds: &[f64], dars: &[f64], norm: Norm, fill: bool, capacity: u64, audios: usize, subs: usize) -> Result<Encoding> {
    let total: f64 = seconds.iter().sum();
    if total <= 0.0 {
        bail!("err.dvd_nothing");
    }
    let audios = audios.clamp(1, 8) as u32;
    let extra = AUDIO_KBPS * audios + 10 * subs.min(32) as u32;
    let room_kbps = (capacity as f64 * MARGIN * 8.0 / 1000.0 / total) - extra as f64;
    if room_kbps < MIN_VIDEO_KBPS as f64 {
        bail!("err.dvd_too_long");
    }
    let top = MAX_VIDEO_KBPS.min(9600 - extra) as f64;
    let want = if fill { top } else { (NORMAL_VIDEO_KBPS as f64).min(top) };
    let video_kbps = room_kbps.min(want).floor() as u32;
    let at_max = fill && room_kbps >= top;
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
    let bytes = (total * (video_kbps + extra) as f64 * 1000.0 / 8.0 * 1.03) as u64;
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
    encode_with(v, enc, norm, &[0], out, progress)
}

/// Convertit une vidéo avec une piste de son par élément de `map` : le numéro de la piste de la vidéo à y
/// mettre (un silence si la vidéo n'a pas de son).
pub fn encode_with(v: &Video, enc: &Encoding, norm: Norm, map: &[usize], out: &Path, progress: &dyn Fn(f64)) -> Result<()> {
    let audios = map.len().max(1);
    let ffmpeg = crate::audiocd::tool("ffmpeg").ok_or_else(|| anyhow!("err.audio_need_ffmpeg"))?;
    let mut c = Command::new(ffmpeg);
    c.args(["-nostdin", "-hide_banner", "-v", "error", "-nostats", "-y", "-i"]).arg(&v.path);
    let have = if v.audio { v.audios.len().max(1) } else { 0 };
    if have == 0 {
        c.args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo", "-map", "0:v:0"]);
        for _ in 0..audios.max(1) {
            c.args(["-map", "1:a:0"]);
        }
        c.arg("-shortest");
    } else {
        c.args(["-map", "0:v:0"]);
        for k in 0..audios {
            let src = map.get(k).copied().unwrap_or(0);
            c.arg("-map").arg(format!("0:a:{}", if src < have { src } else { 0 }));
        }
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
    author_xml_menu(files, enc, norm, every, &[])
}

/// Comme author_xml, avec les pages du menu : (fichier, commandes de ses boutons). Le DVD commence par la
/// première page ; à la fin du film, il revient au menu.
pub fn author_xml_menu(files: &[(String, f64)], enc: &Encoding, norm: Norm, every: u32, menus: &[(String, Vec<String>)]) -> String {
    author_xml_full(files, enc, norm, every, menus, &[String::new()], &[], false)
}

/// Le DVD entier : menus, langues des pistes de son, pistes de sous-titres (`sub_on` : la première affichée
/// dès le début). Avec un menu, les choix faits dans le menu (g1, g2) sont mis au début du film.
#[allow(clippy::too_many_arguments)]
pub fn author_xml_full(files: &[(String, f64)], enc: &Encoding, norm: Norm, every: u32, menus: &[(String, Vec<String>)], audio_langs: &[String], sub_langs: &[String], sub_on: bool) -> String {
    let langs_used = audio_langs.len() > 1 || !sub_langs.is_empty();
    let mut x = if menus.is_empty() {
        String::from("<dvdauthor dest=\"DVD\">\n  <vmgm />\n  <titleset>\n    <titles>\n")
    } else {
        let start = if langs_used { format!("g1=0; g2={}; ", if sub_on && !sub_langs.is_empty() { 64 } else { 0 }) } else { String::new() };
        let mut m = format!("<dvdauthor dest=\"DVD\" jumppad=\"yes\">\n  <vmgm>\n    <fpc>{start}jump vmgm menu 1;</fpc>\n    <menus>\n");
        m += &format!("      <video format=\"{}\" aspect=\"4:3\" />\n      <audio format=\"ac3\" />\n", norm.name());
        for (i, (file, cmds)) in menus.iter().enumerate() {
            m += &format!("      <pgc{}>\n        <vob file=\"{file}\" pause=\"0\" />\n", if i == 0 { " entry=\"title\"" } else { "" });
            for (n, cmd) in cmds.iter().enumerate() {
                m += &format!("        <button name=\"b{}\">{cmd}</button>\n", n + 1);
            }
            m += "        <post>jump cell 1;</post>\n      </pgc>\n";
        }
        m += "    </menus>\n  </vmgm>\n  <titleset>\n    <titles>\n";
        m
    };
    x += &format!("      <video format=\"{}\" aspect=\"{}\"{} />\n", norm.name(), if enc.wide { "16:9" } else { "4:3" }, if enc.wide { " widescreen=\"nopanscan\"" } else { "" });
    for l in audio_langs.iter().take(8) {
        let l = lang_code(l);
        x += &if l.is_empty() { "      <audio format=\"ac3\" channels=\"2\" />\n".to_string() } else { format!("      <audio format=\"ac3\" channels=\"2\" lang=\"{l}\" />\n") };
    }
    if audio_langs.is_empty() {
        x += "      <audio format=\"ac3\" channels=\"2\" />\n";
    }
    for l in sub_langs.iter().take(32) {
        let l = lang_code(l);
        x += &if l.is_empty() { "      <subpicture />\n".to_string() } else { format!("      <subpicture lang=\"{l}\" />\n") };
    }
    x += "      <pgc>\n";
    if langs_used && !menus.is_empty() {
        x += "        <pre>audio=g1; subtitle=g2;</pre>\n";
    } else if sub_on && !sub_langs.is_empty() {
        x += "        <pre>subtitle=64;</pre>\n";
    }
    for (f, secs) in files {
        x += &format!("        <vob file=\"{f}\" chapters=\"{}\" />\n", chapters(*secs, every));
    }
    if !menus.is_empty() {
        x += "        <post>call vmgm menu 1;</post>\n";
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
    /// Menu du DVD (pages dessinées par l'écran de TAMGA) ; rien : le DVD commence tout de suite.
    #[serde(default)]
    pub menu: Option<Menu>,
    /// Langue de chaque piste de son du DVD (vide : autant de pistes que la vidéo qui en a le plus).
    #[serde(default)]
    pub audio_langs: Vec<String>,
    /// Pour chaque vidéo, sa piste de son (numéro) dans chaque piste du DVD (vide : rangées par langue).
    #[serde(default)]
    pub audio_map: Vec<Vec<usize>>,
    /// Pistes de sous-titres du DVD.
    #[serde(default)]
    pub subs: Vec<SubStream>,
    /// Sous-titres affichés dès le début (la première piste).
    #[serde(default)]
    pub sub_on: bool,
    /// Taille des sous-titres : « small », « large » ; sinon moyenne.
    #[serde(default)]
    pub sub_size: String,
    /// Couleur des sous-titres : « yellow » ; sinon blanc.
    #[serde(default)]
    pub sub_color: String,
}

/// Une piste de sous-titres du DVD : sa langue, et pour chaque vidéo (dans l'ordre) d'où viennent ses
/// sous-titres : « stream:N » (dans la vidéo), un fichier (.srt, .ass, .ssa, .vtt), ou rien.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SubStream {
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub sources: Vec<Option<String>>,
}

/// Range les pistes des vidéos (son ou sous-titres) en pistes du DVD, par langue : une piste du DVD par
/// langue (dans l'ordre où elles apparaissent), 8 au plus. Une piste sans langue va dans la première piste du
/// DVD que sa vidéo n'a pas encore remplie (sinon une nouvelle). Rend les langues des pistes du DVD et, pour
/// chaque vidéo, le numéro de sa piste dans chaque piste du DVD (rien : elle n'en a pas).
pub fn group_tracks(lists: &[&[Track]]) -> (Vec<String>, Vec<Vec<Option<usize>>>) {
    let mut langs: Vec<String> = Vec::new();
    for l in lists {
        for t in l.iter() {
            if !t.lang.is_empty() && !langs.contains(&t.lang) && langs.len() < 8 {
                langs.push(t.lang.clone());
            }
        }
    }
    let mut map: Vec<Vec<Option<usize>>> = lists.iter().map(|_| vec![None; langs.len()]).collect();
    for (v, l) in lists.iter().enumerate() {
        for (i, t) in l.iter().enumerate() {
            if let Some(k) = langs.iter().position(|x| *x == t.lang) {
                if map[v][k].is_none() {
                    map[v][k] = Some(i);
                }
            }
        }
    }
    for (v, l) in lists.iter().enumerate() {
        for (i, t) in l.iter().enumerate() {
            if !t.lang.is_empty() && langs.contains(&t.lang) {
                continue;
            }
            if let Some(k) = (0..langs.len()).find(|k| map[v][*k].is_none()) {
                map[v][k] = Some(i);
            } else if langs.len() < 8 {
                langs.push(String::new());
                for m in map.iter_mut() {
                    m.push(None);
                }
                let k = langs.len() - 1;
                map[v][k] = Some(i);
            }
        }
    }
    (langs, map)
}

/// Les pistes de sous-titres faites d'office : rangées par langue (voir `group_tracks`).
pub fn auto_subs(videos: &[Video]) -> Vec<SubStream> {
    let lists: Vec<&[Track]> = videos.iter().map(|v| v.subs.as_slice()).collect();
    let (langs, map) = group_tracks(&lists);
    langs
        .into_iter()
        .enumerate()
        .map(|(k, lang)| SubStream {
            lang,
            sources: videos.iter().zip(&map).map(|(v, m)| m[k].map(|i| { let t = &v.subs[i]; t.file.clone().unwrap_or_else(|| format!("stream:{}", t.stream)) })).collect(),
        })
        .collect()
}

/// Langues des pistes de son du DVD : celles du plan, sinon celles des vidéos rangées par langue. Au moins
/// une piste, 8 au plus.
pub fn audio_langs(plan: &Plan, videos: &[Video]) -> Vec<String> {
    if !plan.audio_langs.is_empty() {
        return plan.audio_langs.iter().take(8).map(|l| lang_code(l)).collect();
    }
    let lists: Vec<&[Track]> = videos.iter().map(|v| v.audios.as_slice()).collect();
    let (langs, _) = group_tracks(&lists);
    if langs.is_empty() {
        vec![String::new()]
    } else {
        langs
    }
}

/// Pour chaque vidéo, sa piste de son dans chaque piste du DVD (celles du plan, sinon rangées par langue ;
/// une vidéo sans cette langue garde sa première piste).
pub fn audio_map(plan: &Plan, videos: &[Video], n: usize) -> Vec<Vec<usize>> {
    let lists: Vec<&[Track]> = videos.iter().map(|v| v.audios.as_slice()).collect();
    let (_, auto) = group_tracks(&lists);
    videos
        .iter()
        .enumerate()
        .map(|(i, v)| {
            (0..n)
                .map(|k| {
                    let have = v.audios.len().max(1);
                    plan.audio_map.get(i).and_then(|m| m.get(k).copied()).or_else(|| auto.get(i).and_then(|m| m.get(k).copied().flatten())).filter(|x| *x < have).unwrap_or(0)
                })
                .collect()
        })
        .collect()
}

/// Menu du DVD : des pages (fond avec textes et boutons, dessinés par l'écran), leurs boutons, et une musique
/// de fond qui tourne en boucle.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Menu {
    #[serde(default)]
    pub music: Option<String>,
    pub pages: Vec<MenuPage>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MenuPage {
    /// Image de la page (« data:image/png;base64,… »), en 4:3 ; mise à la taille du DVD.
    pub image: String,
    /// Même taille, transparente sauf les marques des boutons (couleur du bouton choisi).
    pub highlight: String,
    pub buttons: Vec<MenuButton>,
}

/// Un bouton : sa place (fractions de la page, de 0 à 1) et ce qu'il fait : « all » (tout lire), « video:N »
/// (la vidéo N, depuis 0), « chapter:N » (le chapitre N, depuis 1), « page:N » (la page N du menu, depuis 0).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct MenuButton {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub action: String,
}

/// Les chapitres du titre, dans l'ordre : (vidéo, moment en secondes). Le chapitre N est l'élément N-1.
pub fn chapter_list(seconds: &[f64], every: u32) -> Vec<(usize, f64)> {
    let mut v = Vec::new();
    for (i, s) in seconds.iter().enumerate() {
        for c in chapters(*s, every).split(',') {
            let t = c.split(':').fold(0.0, |acc, x| acc * 60.0 + x.parse::<f64>().unwrap_or(0.0));
            v.push((i, t));
        }
    }
    v
}

/// La commande du lecteur de DVD pour un bouton.
pub fn button_command(action: &str, starts: &[usize]) -> Result<String> {
    button_command_at(action, starts, 0)
}

/// Même chose, pour un bouton de la page `page` (depuis 0) : « audio:N » (piste de son N, depuis 0),
/// « sub:N » (sous-titres N affichés), « sub:off » (sans sous-titres) gardent le choix (g1 : son, g2 :
/// sous-titres, mis au début du film) et restent sur la page.
pub fn button_command_at(action: &str, starts: &[usize], page: usize) -> Result<String> {
    if let Some(n) = action.strip_prefix("audio:").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < 8) {
        return Ok(format!("g1={n}; jump menu {};", page + 1));
    }
    if action == "sub:off" {
        return Ok(format!("g2=0; jump menu {};", page + 1));
    }
    if let Some(n) = action.strip_prefix("sub:").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < 32) {
        return Ok(format!("g2={}; jump menu {};", 64 + n, page + 1));
    }
    let (kind, n) = action.split_once(':').map(|(k, n)| (k, n.parse::<usize>().ok())).unwrap_or((action, None));
    Ok(match (kind, n) {
        ("all", _) => "jump title 1;".into(),
        ("video", Some(i)) => format!("jump title 1 chapter {};", starts.get(i).ok_or_else(|| anyhow!("err.dvd_menu"))?),
        ("chapter", Some(c)) if c >= 1 => format!("jump title 1 chapter {c};"),
        ("page", Some(p)) => format!("jump menu {};", p + 1),
        _ => bail!("err.dvd_menu"),
    })
}

/// Les boutons d'une page pour spumux : coordonnées paires dans l'image du DVD, et le passage de l'un à
/// l'autre avec les flèches de la télécommande (dans l'ordre de la page).
pub fn spumux_xml(page: &MenuPage, norm: Norm, highlight: &str) -> String {
    let (w, h) = (720.0, norm.height() as f64);
    let even = |v: f64, max: f64| ((v.clamp(0.0, max) / 2.0).floor() as u32) * 2;
    let n = page.buttons.len();
    let mut x = format!("<subpictures format=\"{}\">\n  <stream>\n    <spu force=\"yes\" start=\"00:00:00.00\" highlight=\"{highlight}\" select=\"{highlight}\">\n", norm.name().to_uppercase());
    for (i, b) in page.buttons.iter().enumerate() {
        let (x0, y0) = (even(b.x * w, w - 2.0), even(b.y * h, h - 2.0));
        let (x1, y1) = (even((b.x + b.w) * w, w).max(x0 + 2), even((b.y + b.h) * h, h).max(y0 + 2));
        let prev = format!("b{}", if i == 0 { n } else { i });
        let next = format!("b{}", if i + 1 == n { 1 } else { i + 2 });
        x += &format!("      <button name=\"b{}\" x0=\"{x0}\" y0=\"{y0}\" x1=\"{x1}\" y1=\"{y1}\" up=\"{prev}\" down=\"{next}\" left=\"{prev}\" right=\"{next}\" />\n", i + 1);
    }
    x += "    </spu>\n  </stream>\n</subpictures>\n";
    x
}

/// Prépare l'image de fond d'une page (à la taille du DVD) et l'image des boutons (2 couleurs au plus :
/// transparent, et la couleur du bouton choisi ; spumux n'en accepte pas plus).
fn menu_images(page: &MenuPage, norm: Norm, bg: &Path, hl: &Path) -> Result<()> {
    let (w, h) = (720u32, norm.height());
    let img = image::load_from_memory(&crate::cover::from_base64(&page.image)?).map_err(|_| anyhow!("err.dvd_menu"))?;
    img.resize_exact(w, h, image::imageops::FilterType::Lanczos3).to_rgb8().save(bg)?;
    let mark = image::load_from_memory(&crate::cover::from_base64(&page.highlight)?).map_err(|_| anyhow!("err.dvd_menu"))?;
    let mark = mark.resize_exact(w, h, image::imageops::FilterType::Nearest).to_rgba8();
    let color = mark.pixels().find(|p| p[3] >= 128).map(|p| [p[0], p[1], p[2]]).unwrap_or([255, 220, 0]);
    let out = image::RgbaImage::from_fn(w, h, |x, y| if mark.get_pixel(x, y)[3] >= 128 { image::Rgba([color[0], color[1], color[2], 255]) } else { image::Rgba([0, 0, 0, 0]) });
    out.save(hl)?;
    Ok(())
}

/// Une page de menu en vidéo de DVD (image fixe, musique ou silence), avec ses boutons (spumux).
fn menu_video(dir: &Path, i: usize, page: &MenuPage, norm: Norm, music: Option<&Path>, secs: f64) -> Result<String> {
    let bg = dir.join(format!("menu{i}.png"));
    let hl = dir.join(format!("menu{i}-boutons.png"));
    menu_images(page, norm, &bg, &hl)?;
    let mpg = dir.join(format!("menu{i}.mpg"));
    let ffmpeg = crate::audiocd::tool("ffmpeg").ok_or_else(|| anyhow!("err.audio_need_ffmpeg"))?;
    let mut c = Command::new(ffmpeg);
    c.args(["-nostdin", "-hide_banner", "-v", "error", "-y", "-loop", "1", "-framerate", norm.fps(), "-i"]).arg(&bg);
    match music {
        Some(m) => {
            c.arg("-i").arg(m);
        }
        None => {
            c.args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo"]);
        }
    }
    let (sn, sd) = sar(4.0 / 3.0, 720, norm.height());
    c.args(["-map", "0:v:0", "-map", "1:a:0"]).arg("-t").arg(format!("{secs:.2}"));
    c.arg("-vf").arg(format!("scale=720:{},setsar={sn}/{sd},format=yuv420p", norm.height()));
    c.args(["-target", if norm == Norm::Pal { "pal-dvd" } else { "ntsc-dvd" }, "-aspect", "4:3", "-b:v", "6000k"]);
    c.args(["-c:a", "ac3", "-b:a", "192k", "-ar", "48000", "-ac", "2"]).arg(&mpg);
    hide(&mut c);
    crate::disc::run_lines(c, &mut |_| {}).map_err(|e| anyhow!("err.dvd_menu: {}", e.lines().last().unwrap_or("")))?;
    let xml = dir.join(format!("menu{i}.xml"));
    std::fs::write(&xml, spumux_xml(page, norm, &hl.file_name().unwrap_or_default().to_string_lossy()))?;
    let name = format!("menu{i}-dvd.mpg");
    let o = Command::new("spumux")
        .current_dir(dir)
        .env("VIDEO_FORMAT", if norm == Norm::Pal { "PAL" } else { "NTSC" })
        .arg(&xml)
        .stdin(std::fs::File::open(&mpg)?)
        .stdout(std::fs::File::create(dir.join(&name))?)
        .output()?;
    if !o.status.success() {
        bail!("err.dvd_menu: {}", String::from_utf8_lossy(&o.stderr).lines().filter(|l| l.contains("ERR")).last().unwrap_or(""));
    }
    let _ = std::fs::remove_file(&mpg);
    Ok(name)
}

/// Une petite image d'une vidéo à un moment donné (pour les boutons du menu) : « data:image/jpeg;… ».
pub fn thumbnail(path: &Path, at: f64, width: u32) -> Result<String> {
    use base64::Engine;
    let ffmpeg = crate::audiocd::tool("ffmpeg").ok_or_else(|| anyhow!("err.audio_need_ffmpeg"))?;
    let mut c = Command::new(ffmpeg);
    c.args(["-nostdin", "-v", "error", "-ss"]).arg(format!("{:.2}", at.max(0.0))).arg("-i").arg(path);
    c.args(["-frames:v", "1", "-vf"]).arg(format!("scale={width}:-2")).args(["-f", "image2pipe", "-c:v", "mjpeg", "-q:v", "4", "-"]);
    hide(&mut c);
    let o = c.output()?;
    if !o.status.success() || o.stdout.is_empty() {
        bail!("err.dvd_unreadable: {}", path.display());
    }
    Ok(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(o.stdout)))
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
    let alangs = audio_langs(plan, &videos);
    let amap = audio_map(plan, &videos, alangs.len());
    let subs: Vec<&SubStream> = plan.subs.iter().take(32).collect();
    let enc = choose_with(&secs, &dars, plan.norm, plan.fill, capacity, alangs.len(), subs.len())?;
    let font = if subs.iter().any(|s| s.sources.iter().any(Option::is_some)) { Some(subtitle_font().ok_or_else(|| anyhow!("err.dvd_sub_font"))?) } else { None };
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
        let out = dir.path().join(&name);
        encode_with(v, &enc, plan.norm, &amap[i], &out, &|f| progress("convert", (((done + f * v.seconds) / total) * 100.0).min(99.0) as u32))?;
        // Sous-titres : dessinés par spumux, une piste après l'autre.
        for (n, st) in subs.iter().enumerate() {
            let Some(Some(src)) = st.sources.get(i) else { continue };
            let srt = dir.path().join(format!("video{:02}-{n}.srt", i + 1));
            subtitle_srt(src, Path::new(&v.path), &srt)?;
            let xml = dir.path().join(format!("video{:02}-{n}.xml", i + 1));
            std::fs::write(&xml, spumux_sub_xml(&srt, font.as_deref().unwrap_or(Path::new("")), plan.norm, &plan.sub_size, &plan.sub_color))?;
            add_subpicture(&out, n, &xml).map_err(|e| anyhow!("err.dvd_subtitles: {} — {e}", Path::new(src.strip_prefix("stream:").map(|_| v.path.as_str()).unwrap_or(src)).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()))?;
            let _ = std::fs::remove_file(&srt);
            let _ = std::fs::remove_file(&xml);
        }
        done += v.seconds;
        files.push((name, v.seconds));
    }
    progress("convert", 100);
    // Menu : chaque page devient une petite vidéo avec ses boutons.
    let mut menus = Vec::new();
    if let Some(menu) = plan.menu.as_ref().filter(|m| !m.pages.is_empty()) {
        progress("menu", 0);
        let music = menu.music.as_ref().map(PathBuf::from).filter(|p| p.is_file());
        let secs = music.as_ref().and_then(|m| crate::audiocd::song(m).ok()).map(|s| s.seconds.clamp(10.0, 120.0)).unwrap_or(20.0);
        let mut starts = Vec::new();
        let mut n = 1usize;
        for (_, s) in &files {
            starts.push(n);
            n += chapters(*s, plan.chapters).split(',').count();
        }
        for (i, page) in menu.pages.iter().enumerate() {
            let cmds: Vec<String> = page.buttons.iter().map(|b| button_command_at(&b.action, &starts, i)).collect::<Result<_>>()?;
            let file = menu_video(dir.path(), i, page, plan.norm, music.as_deref(), secs)?;
            menus.push((file, cmds));
            progress("menu", ((i + 1) * 100 / menu.pages.len()) as u32);
        }
    }
    progress("author", 0);
    let sub_langs: Vec<String> = subs.iter().map(|s| s.lang.clone()).collect();
    std::fs::write(dir.path().join("dvd.xml"), author_xml_full(&files, &enc, plan.norm, plan.chapters, &menus, &alangs, &sub_langs, plan.sub_on))?;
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

/* ------------------------------------------------------------------ sous-titres */

/// Police des sous-titres (DejaVu Sans, Liberation Sans, Noto Sans… : celle que fontconfig propose).
pub fn subtitle_font() -> Option<PathBuf> {
    for name in ["DejaVu Sans:bold", "Liberation Sans:bold", "Noto Sans:bold", "sans-serif:bold"] {
        if let Ok(o) = Command::new("fc-match").args(["-f", "%{file}", name]).output() {
            let p = PathBuf::from(String::from_utf8_lossy(&o.stdout).trim());
            if p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ttf") || e.eq_ignore_ascii_case("otf")) {
                return Some(p);
            }
        }
    }
    ["/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf", "/usr/share/fonts/truetype/DejaVuSans-Bold.ttf", "/usr/share/fonts/liberation/LiberationSans-Bold.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf"]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
}

/// Texte de sous-titres propre pour spumux : UTF-8 (les vieux fichiers en Windows-1252 sont convertis), sans
/// les marques de style (<i>, {\an8}…), fins de ligne Unix.
pub fn clean_srt(bytes: &[u8]) -> String {
    let text = match std::str::from_utf8(bytes) {
        Ok(t) => t.to_string(),
        // Windows-1252 : les octets 0x80-0x9F ont leurs propres lettres (€, œ, ’…), le reste comme Latin-1.
        Err(_) => bytes
            .iter()
            .map(|&b| match b {
                0x80 => '€',
                0x82 => '‚',
                0x84 => '„',
                0x85 => '…',
                0x8C => 'Œ',
                0x91 => '‘',
                0x92 => '’',
                0x93 => '“',
                0x94 => '”',
                0x96 => '–',
                0x97 => '—',
                0x9C => 'œ',
                0x9F => 'Ÿ',
                b => b as char,
            })
            .collect(),
    };
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::with_capacity(text.len());
    let mut skip: Option<char> = None;
    for c in text.chars() {
        match (skip, c) {
            (Some(end), c) if c == end => skip = None,
            (Some(_), _) => {}
            (None, '<') => skip = Some('>'),
            (None, '{') => skip = Some('}'),
            (None, c) => out.push(c),
        }
    }
    out
}

/// Prépare les sous-titres d'une vidéo en .srt : `src` est « stream:N » (dans la vidéo) ou un fichier.
pub fn subtitle_srt(src: &str, video: &Path, out: &Path) -> Result<()> {
    let raw = out.with_extension("raw.srt");
    let from_ffmpeg = |input: &Path, map: Option<String>| -> Result<()> {
        let ffmpeg = crate::audiocd::tool("ffmpeg").ok_or_else(|| anyhow!("err.audio_need_ffmpeg"))?;
        let mut c = Command::new(ffmpeg);
        c.args(["-nostdin", "-hide_banner", "-v", "error", "-y", "-i"]).arg(input);
        if let Some(m) = map {
            c.arg("-map").arg(m);
        }
        c.args(["-c:s", "srt", "-f", "srt"]).arg(&raw);
        hide(&mut c);
        let o = c.output()?;
        if !o.status.success() {
            bail!("{}", String::from_utf8_lossy(&o.stderr).lines().last().unwrap_or("ffmpeg"));
        }
        Ok(())
    };
    if let Some(n) = src.strip_prefix("stream:") {
        from_ffmpeg(video, Some(format!("0:s:{}", n.parse::<usize>().unwrap_or(0))))?;
    } else {
        let p = Path::new(src);
        if !p.is_file() {
            bail!("err.disc_missing_file: {src}");
        }
        if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("srt")) {
            std::fs::copy(p, &raw)?;
        } else {
            from_ffmpeg(p, None)?;
        }
    }
    let text = clean_srt(&std::fs::read(&raw)?);
    let _ = std::fs::remove_file(&raw);
    std::fs::write(out, text)?;
    Ok(())
}

/// Fichier de spumux qui dessine un .srt en sous-titres du DVD (texte avec un contour noir, en bas).
pub fn spumux_sub_xml(srt: &Path, font: &Path, norm: Norm, size: &str, color: &str) -> String {
    let px = match size {
        "small" => 22.0,
        "large" => 34.0,
        _ => 28.0,
    };
    let fill = if color == "yellow" { "rgba(255,225,40,255)" } else { "rgba(255,255,255,255)" };
    let fps = if norm == Norm::Pal { "25" } else { "29.97" };
    let esc = |p: &Path| p.to_string_lossy().replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;");
    format!(
        "<subpictures format=\"{}\">\n  <stream>\n    <textsub filename=\"{}\" characterset=\"UTF-8\" fontsize=\"{px:.1}\" font=\"{}\" horizontal-alignment=\"center\" vertical-alignment=\"bottom\" left-margin=\"60\" right-margin=\"60\" top-margin=\"20\" bottom-margin=\"{}\" subtitle-fps=\"{fps}\" movie-fps=\"{fps}\" movie-width=\"720\" movie-height=\"{}\" fill-color=\"{fill}\" outline-color=\"rgba(0,0,0,255)\" outline-thickness=\"2.5\" />\n  </stream>\n</subpictures>\n",
        norm.name().to_uppercase(),
        esc(srt),
        esc(font),
        if norm == Norm::Pal { 40 } else { 34 },
        norm.height() - 2
    )
}

/// Ajoute la piste de sous-titres `n` à une vidéo du DVD (spumux).
fn add_subpicture(mpg: &Path, n: usize, xml: &Path) -> Result<()> {
    let tmp = mpg.with_extension("sub.mpg");
    let input = std::fs::File::open(mpg)?;
    let output = std::fs::File::create(&tmp)?;
    let mut c = Command::new("spumux");
    c.arg("-s").arg(n.to_string()).arg(xml).stdin(input).stdout(output).stderr(std::process::Stdio::piped());
    if let Some(d) = xml.parent() {
        c.current_dir(d);
    }
    let o = c.output()?;
    if !o.status.success() {
        let _ = std::fs::remove_file(&tmp);
        bail!("{}", String::from_utf8_lossy(&o.stderr).lines().filter(|l| l.contains("ERR")).last().unwrap_or("spumux"));
    }
    std::fs::rename(&tmp, mpg)?;
    Ok(())
}

/// Place libre (octets) là où est `p` (Linux : df).
pub fn free_space(p: &Path) -> Option<u64> {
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

    #[test]
    fn menu_parts() {
        assert_eq!(chapter_list(&[700.0, 100.0], 5), vec![(0, 0.0), (0, 300.0), (0, 600.0), (1, 0.0)]);
        let starts = [1, 4];
        assert_eq!(button_command("all", &starts).unwrap(), "jump title 1;");
        assert_eq!(button_command("video:1", &starts).unwrap(), "jump title 1 chapter 4;");
        assert_eq!(button_command("chapter:3", &starts).unwrap(), "jump title 1 chapter 3;");
        assert_eq!(button_command("page:1", &starts).unwrap(), "jump menu 2;");
        assert!(button_command("video:9", &starts).is_err() && button_command("chapter:0", &starts).is_err() && button_command("danse", &starts).is_err());
        let page = MenuPage { image: String::new(), highlight: String::new(), buttons: vec![MenuButton { x: 0.1, y: 0.5, w: 0.3, h: 0.08, action: "all".into() }, MenuButton { x: 0.6, y: 0.5, w: 0.3, h: 0.08, action: "page:1".into() }] };
        let x = spumux_xml(&page, Norm::Pal, "hl.png");
        assert!(x.contains("<subpictures format=\"PAL\">") && x.contains("highlight=\"hl.png\""), "{x}");
        assert!(x.contains("<button name=\"b1\" x0=\"72\" y0=\"288\" x1=\"288\" y1=\"334\" up=\"b2\" down=\"b2\""), "{x}");
        let enc = Encoding { width: 720, height: 576, wide: true, video_kbps: 6000, audio_kbps: 192, bytes: 0, at_max: false };
        let xml = author_xml_menu(&[("v1.mpg".into(), 60.0)], &enc, Norm::Pal, 5, &[("menu0-dvd.mpg".into(), vec!["jump title 1;".into()])]);
        assert!(xml.contains("jumppad=\"yes\"") && xml.contains("<fpc>jump vmgm menu 1;</fpc>") && xml.contains("<pgc entry=\"title\">"));
        assert!(xml.contains("<button name=\"b1\">jump title 1;</button>") && xml.contains("<post>call vmgm menu 1;</post>"));
    }

    /// Langues, sous-titres, choix du menu.
    #[test]
    fn languages() {
        assert_eq!(lang_code("fre"), "fr");
        assert_eq!(lang_code("English"), "en");
        assert_eq!(lang_code("TUR"), "tr");
        assert_eq!(lang_code("de"), "de");
        assert_eq!(lang_code("und"), "");
        assert_eq!(lang_code("Version 2"), "");
        let d = tempfile::tempdir().unwrap();
        for f in ["film.mp4", "film.fr.srt", "film.English.srt", "film.ass", "autre.srt", "film.fr.txt"] {
            std::fs::write(d.path().join(f), "x").unwrap();
        }
        let s = side_subs(&d.path().join("film.mp4"));
        let names: Vec<(String, String)> = s.iter().map(|t| (t.title.clone(), t.lang.clone())).collect();
        assert_eq!(names, vec![("film.English.srt".into(), "en".into()), ("film.ass".into(), "".into()), ("film.fr.srt".into(), "fr".into())]);
        // Vieux fichier en Windows-1252, avec des marques de style.
        let old = b"1\r\n00:00:01,000 --> 00:00:02,000\r\n<i>\xc9t\xe9 \x85 Metz</i> {\\an8}\x9c\r\n";
        assert_eq!(clean_srt(old), "1\n00:00:01,000 --> 00:00:02,000\nÉté … Metz œ\n");
        assert_eq!(clean_srt("\u{feff}Bonjour".as_bytes()), "Bonjour");
        // Boutons des langues : le choix est gardé, on reste sur la page.
        assert_eq!(button_command_at("audio:1", &[1], 2).unwrap(), "g1=1; jump menu 3;");
        assert_eq!(button_command_at("sub:0", &[1], 2).unwrap(), "g2=64; jump menu 3;");
        assert_eq!(button_command_at("sub:off", &[1], 0).unwrap(), "g2=0; jump menu 1;");
        assert!(button_command_at("audio:9", &[1], 0).is_err());
        // Pistes faites d'office.
        let mut v1 = video_from_probe(Path::new("a.mkv"), r#"{"format":{"duration":"60"},"streams":[{"codec_type":"video","width":1280,"height":720},{"codec_type":"audio","tags":{"language":"fre"}},{"codec_type":"audio","tags":{"language":"eng","title":"VO"}},{"codec_type":"subtitle","codec_name":"subrip","tags":{"language":"fre"}},{"codec_type":"subtitle","codec_name":"hdmv_pgs_subtitle"},{"codec_type":"subtitle","codec_name":"ass","tags":{"language":"eng"}}]}"#).unwrap();
        assert_eq!(v1.audios.iter().map(|t| t.lang.as_str()).collect::<Vec<_>>(), vec!["fr", "en"]);
        assert_eq!(v1.audios[1].title, "VO");
        assert_eq!(v1.subs.iter().map(|t| (t.lang.as_str(), t.stream)).collect::<Vec<_>>(), vec![("fr", 0), ("en", 2)]);
        v1.subs.push(Track { lang: "tr".into(), title: String::new(), stream: 0, file: Some("/x/a.tr.srt".into()) });
        let v2 = video_from_probe(Path::new("b.mp4"), r#"{"format":{"duration":"30"},"streams":[{"codec_type":"video","width":640,"height":480},{"codec_type":"audio"}]}"#).unwrap();
        let subs = auto_subs(&[v1.clone(), v2.clone()]);
        assert_eq!(subs.len(), 3);
        assert_eq!(subs[0], SubStream { lang: "fr".into(), sources: vec![Some("stream:0".into()), None] });
        assert_eq!(subs[2].sources[0].as_deref(), Some("/x/a.tr.srt"));
        let plan = Plan::default();
        assert_eq!(audio_langs(&plan, &[v2.clone(), v1.clone()]), vec!["fr".to_string(), "en".to_string()]);
        // Rangement par langue : une vidéo en anglais seulement va dans la piste anglaise ; une piste sans
        // langue va dans la première place libre.
        let tr = |l: &str| Track { lang: l.into(), ..Default::default() };
        let a = [tr("fr"), tr("en")];
        let b = [tr("en")];
        let c = [tr("")];
        let d = [tr("de"), tr("")];
        let (langs, map) = group_tracks(&[&a, &b, &c, &d]);
        assert_eq!(langs, vec!["fr", "en", "de"]);
        assert_eq!(map, vec![vec![Some(0), Some(1), None], vec![None, Some(0), None], vec![Some(0), None, None], vec![Some(1), None, Some(0)]]);
        let vids: Vec<Video> = [&a[..], &b[..]].iter().map(|l| Video { audios: l.to_vec(), audio: true, ..v2.clone() }).collect();
        assert_eq!(audio_map(&plan, &vids, 2), vec![vec![0, 1], vec![0, 0]]);
        assert_eq!(audio_map(&Plan { audio_map: vec![vec![1, 0]], ..Default::default() }, &vids, 2)[0], vec![1, 0]);
        assert_eq!(audio_langs(&Plan { audio_langs: vec!["English".into()], ..Default::default() }, &[v1]), vec!["en".to_string()]);
        // Le fichier de dvdauthor : langues, sous-titres, choix du menu mis au début du film.
        let enc = choose_with(&[60.0], &[1.78], Norm::Pal, true, DVD5, 2, 3).unwrap();
        assert_eq!(enc.video_kbps, MAX_VIDEO_KBPS);
        let one = choose_with(&[5400.0], &[1.78], Norm::Pal, true, DVD5, 1, 0).unwrap();
        let three = choose_with(&[5400.0], &[1.78], Norm::Pal, true, DVD5, 3, 2).unwrap();
        assert_eq!(one.video_kbps - three.video_kbps, 2 * AUDIO_KBPS + 20);
        let x = author_xml_full(&[("video01.mpg".into(), 60.0)], &enc, Norm::Pal, 0, &[("menu1.mpg".into(), vec!["jump title 1;".into()])], &["fr".into(), "en".into()], &["fr".into(), "".into()], true);
        assert!(x.contains("<fpc>g1=0; g2=64; jump vmgm menu 1;</fpc>"), "{x}");
        assert!(x.contains("<audio format=\"ac3\" channels=\"2\" lang=\"fr\" />") && x.contains("lang=\"en\""), "{x}");
        assert!(x.contains("<subpicture lang=\"fr\" />") && x.contains("<subpicture />"), "{x}");
        assert!(x.contains("<pre>audio=g1; subtitle=g2;</pre>"), "{x}");
        let x = author_xml_full(&[("video01.mpg".into(), 60.0)], &enc, Norm::Pal, 0, &[], &["fr".into()], &["fr".into()], true);
        assert!(x.contains("<pre>subtitle=64;</pre>") && !x.contains("g1"), "{x}");
        let sx = spumux_sub_xml(Path::new("/t/a&b.srt"), Path::new("/f/DejaVu.ttf"), Norm::Ntsc, "large", "yellow");
        assert!(sx.contains("fontsize=\"34.0\"") && sx.contains("a&amp;b.srt") && sx.contains("movie-height=\"478\"") && sx.contains("255,225,40"), "{sx}");
    }

    #[test]
    fn makes_dvd_with_languages() {
        if cfg!(windows) || !tools_missing().is_empty() || subtitle_font().is_none() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let ff = crate::audiocd::tool("ffmpeg").unwrap();
        // Une vidéo avec deux langues et des sous-titres dedans, une autre avec un .srt à côté.
        let srt_in = d.path().join("dedans.srt");
        std::fs::write(&srt_in, "1\n00:00:01,000 --> 00:00:03,000\nBonjour\n").unwrap();
        let a = d.path().join("film.mkv");
        assert!(Command::new(&ff)
            .args(["-v", "error", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=25:duration=5", "-f", "lavfi", "-i", "sine=f=400:duration=5", "-f", "lavfi", "-i", "sine=f=800:duration=5", "-i"])
            .arg(&srt_in)
            .args(["-map", "0", "-map", "1", "-map", "2", "-map", "3", "-c:s", "srt", "-metadata:s:a:0", "language=fre", "-metadata:s:a:1", "language=eng", "-metadata:s:s:0", "language=fre", "-shortest"])
            .arg(&a)
            .status()
            .unwrap()
            .success());
        let b = d.path().join("court.mp4");
        assert!(Command::new(&ff).args(["-v", "error", "-f", "lavfi", "-i", "testsrc=size=320x240:rate=25:duration=4", "-f", "lavfi", "-i", "sine=duration=4", "-shortest"]).arg(&b).status().unwrap().success());
        std::fs::write(d.path().join("court.en.srt"), b"1\r\n00:00:00,500 --> 00:00:02,500\r\n<i>Hello \xe9t\xe9</i>\r\n").unwrap();
        let videos = vec![video(&a).unwrap(), video(&b).unwrap()];
        assert_eq!(videos[0].audios.len(), 2);
        assert_eq!(videos[0].subs.len(), 1);
        assert_eq!(videos[1].subs[0].lang, "en");
        let plan = Plan { videos: vec![a.to_string_lossy().into(), b.to_string_lossy().into()], norm: Norm::Pal, fill: false, chapters: 0, title: "Langues".into(), subs: auto_subs(&videos), sub_on: true, ..Default::default() };
        // Rangés par langue : une piste « fr » (la première vidéo), une piste « en » (la seconde).
        assert_eq!(plan.subs.iter().map(|s| s.lang.as_str()).collect::<Vec<_>>(), vec!["fr", "en"]);
        let iso = d.path().join("dvd.iso");
        make_iso(&plan, DVD5, &iso, &|_, _| {}).unwrap();
        let vob = d.path().join("VTS_01_1.VOB");
        assert!(Command::new("xorriso").args(["-osirrox", "on", "-indev"]).arg(&iso).args(["-extract", "/VIDEO_TS/VTS_01_1.VOB"]).arg(&vob).output().unwrap().status.success());
        let probe = Command::new(crate::audiocd::tool("ffprobe").unwrap()).args(["-v", "error", "-probesize", "50M", "-analyzeduration", "20M", "-show_entries", "stream=codec_name,id", "-of", "csv=p=0"]).arg(&vob).output().unwrap();
        let text = String::from_utf8_lossy(&probe.stdout).to_string();
        assert!(text.contains("ac3,0x80") && text.contains("ac3,0x81"), "{text}");
        assert!(text.contains("dvd_subtitle,0x20") && text.contains("dvd_subtitle,0x21"), "{text}");
        let ifo = d.path().join("VTS_01_0.IFO");
        assert!(Command::new("xorriso").args(["-osirrox", "on", "-indev"]).arg(&iso).args(["-extract", "/VIDEO_TS/VTS_01_0.IFO"]).arg(&ifo).output().unwrap().status.success());
        let bytes = std::fs::read(&ifo).unwrap();
        // Langues écrites dans l'IFO : « fr », « en ».
        assert!(bytes.windows(2).any(|w| w == b"fr") && bytes.windows(2).any(|w| w == b"en"));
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
        // Menu : une page (deux boutons) faite comme l'écran la ferait : fond et marques des boutons en PNG.
        let png = |img: image::RgbaImage| {
            use base64::Engine;
            let mut b = Vec::new();
            img.write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png).unwrap();
            format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b))
        };
        let bg = png(image::RgbaImage::from_pixel(768, 576, image::Rgba([20, 40, 90, 255])));
        let mut marks = image::RgbaImage::new(768, 576);
        for x in 100..300 {
            for y in 300..306 {
                marks.put_pixel(x, y, image::Rgba([255, 200, 0, 200]));
                marks.put_pixel(x + 360, y, image::Rgba([255, 200, 0, 90]));
            }
        }
        let music = d.path().join("musique.ogg");
        assert!(Command::new(&ff).args(["-v", "error", "-f", "lavfi", "-i", "sine=frequency=500:duration=12", "-c:a", "libvorbis"]).arg(&music).status().unwrap().success());
        let menu = Menu {
            music: Some(music.to_string_lossy().into()),
            pages: vec![MenuPage { image: bg, highlight: png(marks), buttons: vec![MenuButton { x: 0.12, y: 0.45, w: 0.28, h: 0.1, action: "all".into() }, MenuButton { x: 0.6, y: 0.45, w: 0.28, h: 0.1, action: "video:1".into() }] }],
        };
        let plan = Plan { videos: vec![a.to_string_lossy().into(), b.to_string_lossy().into()], norm: Norm::Pal, fill: true, chapters: 5, title: "Été 2026".into(), menu: Some(menu), ..Default::default() };
        let iso = d.path().join("dvd.iso");
        let seen = std::sync::Mutex::new(Vec::new());
        let enc = make_iso(&plan, DVD5, &iso, &|s, p| seen.lock().unwrap().push((s.to_string(), p))).unwrap();
        assert!(enc.wide && enc.at_max && enc.width == 720);
        let stages: Vec<String> = seen.lock().unwrap().iter().map(|(s, _)| s.clone()).collect();
        assert!(stages.contains(&"convert".into()) && stages.contains(&"author".into()) && stages.contains(&"image".into()));
        // L'image contient un vrai DVD vidéo, en UDF (ce que lisent les lecteurs de salon).
        let o = Command::new("xorriso").args(["-indev"]).arg(&iso).args(["-find", "/VIDEO_TS", "-type", "f"]).output().unwrap();
        let list = String::from_utf8_lossy(&o.stdout);
        for f in ["VIDEO_TS.IFO", "VIDEO_TS.BUP", "VIDEO_TS.VOB", "VTS_01_0.IFO", "VTS_01_1.VOB"] {
            assert!(list.contains(f), "{f} : {list}");
        }
        assert!(stages.contains(&"menu".into()));
        assert!(thumbnail(&a, 2.0, 160).unwrap().starts_with("data:image/jpeg;base64,"));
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
