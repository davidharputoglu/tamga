//! CD audio : des morceaux de musique (MP3, FLAC, WAV, OGG, Opus, AAC/M4A, ALAC, WMA, AIFF, APE…) ou le
//! son de vidéos, convertis en musique de CD (44,1 kHz, 16 bits, stéréo) puis gravés d'un seul coup
//! (Linux : cdrdao, avec CD-TEXT ; Windows : IMAPI2). Une pause de 0 à 10 secondes entre les morceaux.
//!
//! La conversion est faite par ffmpeg (Linux : installé par TAMGA s'il manque ; Windows : installé avec
//! winget, qui fait partie de Windows 10 et 11).

use anyhow::{anyhow, bail, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Secteurs de musique par seconde (75 secteurs de 2352 octets = 1 seconde).
pub const SECTORS_PER_SECOND: u64 = 75;
/// Octets de musique d'un secteur (588 échantillons stéréo de 16 bits).
pub const SECTOR_BYTES: u64 = 2352;
/// Un morceau de CD dure au moins 4 secondes (norme du CD audio).
pub const MIN_TRACK_SECTORS: u64 = 4 * SECTORS_PER_SECOND;
/// Silence obligatoire avant le premier morceau (2 secondes).
pub const FIRST_PREGAP: u64 = 2 * SECTORS_PER_SECOND;
/// Pause la plus longue proposée entre deux morceaux (secondes).
pub const MAX_PAUSE: u32 = 10;
/// Un CD audio contient 99 morceaux au plus.
pub const MAX_TRACKS: usize = 99;

/// Fichiers de musique, et vidéos dont TAMGA prend le son.
pub const MUSIC_EXT: &[&str] = &["mp3", "flac", "wav", "wave", "ogg", "oga", "opus", "m4a", "aac", "alac", "wma", "aif", "aiff", "aifc", "ape", "wv", "mka", "mp2", "mpc", "ac3", "dts", "tta", "caf", "au", "m4b"];
pub const VIDEO_EXT: &[&str] = &["mp4", "m4v", "mkv", "webm", "avi", "mov", "wmv", "flv", "mpg", "mpeg", "vob", "ts", "m2ts", "mts", "3gp", "ogv", "divx", "asf"];

/// Un morceau lu (ce que ffprobe en dit).
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Song {
    pub path: String,
    /// Nom du fichier, sans l'extension.
    pub name: String,
    /// Titre et artiste notés dans le fichier (vides s'il n'y en a pas).
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Durée en secondes.
    pub seconds: f64,
    /// Le son d'une vidéo.
    pub video: bool,
}

/// Le morceau sur le CD : secteurs (4 secondes au moins).
pub fn song_sectors(seconds: f64) -> u64 {
    ((seconds * SECTORS_PER_SECOND as f64).ceil() as u64).max(MIN_TRACK_SECTORS)
}

/// Place de tout le CD (secteurs) : 2 secondes avant le premier morceau, les morceaux, les pauses.
pub fn total_sectors(seconds: &[f64], pause: u32) -> u64 {
    if seconds.is_empty() {
        return 0;
    }
    FIRST_PREGAP + seconds.iter().map(|s| song_sectors(*s)).sum::<u64>() + (seconds.len() as u64 - 1) * pause.min(MAX_PAUSE) as u64 * SECTORS_PER_SECOND
}

/// Ce qu'il faut graver : les morceaux dans l'ordre, la pause, et le CD-TEXT (titres lus par les
/// lecteurs de salon et de voiture qui le savent).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Plan {
    pub songs: Vec<PlanSong>,
    /// Pause entre deux morceaux (secondes, 0 à 10).
    #[serde(default = "default_pause")]
    pub pause: u32,
    /// Titre et artiste du CD.
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    /// Écrire le CD-TEXT (Linux).
    #[serde(default)]
    pub cdtext: bool,
}

fn default_pause() -> u32 {
    2
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PlanSong {
    pub path: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
}

/// Textes du CD (CD-TEXT).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CdText {
    pub title: String,
    pub artist: String,
    /// (titre, artiste) de chaque morceau.
    pub tracks: Vec<(String, String)>,
}

impl Plan {
    fn cd_text(&self) -> Option<CdText> {
        let t = CdText { title: self.title.trim().into(), artist: self.artist.trim().into(), tracks: self.songs.iter().map(|s| (s.title.trim().to_string(), s.artist.trim().to_string())).collect() };
        let empty = t.title.is_empty() && t.artist.is_empty() && t.tracks.iter().all(|(a, b)| a.is_empty() && b.is_empty());
        (self.cdtext && !empty).then_some(t)
    }
}

/* ------------------------------------------------------------------ ffmpeg */

/// Le programme ffmpeg (ou ffprobe) : celui du système, sinon (Windows) celui installé par winget.
pub fn tool(name: &str) -> Option<PathBuf> {
    if let Ok(dir) = std::env::var("TAMGA_FFMPEG_DIR") {
        let p = Path::new(&dir).join(if cfg!(windows) { format!("{name}.exe") } else { name.to_string() });
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(p) = in_path(name) {
        return Some(p);
    }
    #[cfg(windows)]
    {
        // winget range les programmes « portables » dans WinGet\Links, et le paquet dans WinGet\Packages.
        let local = dirs::data_local_dir()?;
        let link = local.join("Microsoft").join("WinGet").join("Links").join(format!("{name}.exe"));
        if link.is_file() {
            return Some(link);
        }
        let packages = local.join("Microsoft").join("WinGet").join("Packages");
        for e in std::fs::read_dir(&packages).ok()?.flatten() {
            if !e.file_name().to_string_lossy().to_lowercase().contains("ffmpeg") {
                continue;
            }
            for sub in std::fs::read_dir(e.path()).ok().into_iter().flatten().flatten() {
                let p = sub.path().join("bin").join(format!("{name}.exe"));
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Un programme du PATH (Windows : « nom.exe », dossiers séparés par « ; »).
fn in_path(name: &str) -> Option<PathBuf> {
    let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    let found = std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(&exe)).find(|p| p.is_file()));
    if cfg!(windows) {
        found
    } else {
        found.or_else(|| crate::distro::which(name).map(PathBuf::from))
    }
}

/// winget est-il là ? (Windows 10 et 11 : « Programme d'installation d'application ».) Il se lance par son
/// alias d'application, que l'on ne voit pas toujours comme un fichier : on le lance.
#[cfg(windows)]
fn winget_ok() -> bool {
    use std::os::windows::process::CommandExt;
    Command::new("winget").arg("--version").creation_flags(0x0800_0000).output().is_ok_and(|o| o.status.success())
}

/// Outils qui manquent pour un CD audio : ffmpeg (et ffprobe, qui vient avec), et cdrdao sous Linux.
pub fn tools_missing() -> Vec<&'static str> {
    let mut v = Vec::new();
    if tool("ffmpeg").is_none() || tool("ffprobe").is_none() {
        v.push("ffmpeg");
    }
    if !cfg!(windows) && crate::distro::which("cdrdao").is_none() {
        v.push("cdrdao");
    }
    v
}

/// Installe ce qui manque. Linux : par le gestionnaire de paquets (mot de passe administrateur).
/// Windows : ffmpeg avec winget, pour l'utilisateur seulement (sans droits d'administrateur).
pub fn install_tools(sys: &crate::distro::SystemInfo, elevation: crate::install::Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    let missing = tools_missing();
    if missing.is_empty() {
        return Ok(());
    }
    if cfg!(windows) {
        let mut on_line = on_line;
        #[cfg(windows)]
        if !winget_ok() {
            bail!("err.audio_need_winget");
        }
        let mut c = Command::new("winget");
        c.args(["install", "--id", "Gyan.FFmpeg.Essentials", "-e", "--scope", "user", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"]);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000);
        }
        let out = c.output()?;
        for l in String::from_utf8_lossy(&out.stdout).lines().chain(String::from_utf8_lossy(&out.stderr).lines()) {
            let l = l.trim_matches(|c: char| c.is_whitespace() || "-\\|/".contains(c));
            if !l.is_empty() {
                on_line(l.to_string());
            }
        }
        if tool("ffmpeg").is_none() {
            bail!("err.audio_need_ffmpeg");
        }
        return Ok(());
    }
    let Some(m) = crate::sysrepo::Manager::detect(sys) else { bail!("err.audio_need_ffmpeg") };
    let needs: Vec<crate::builddeps::Need> = missing.iter().map(|t| crate::builddeps::Need::Tool(t.to_string())).collect();
    crate::builddeps::install(&needs, m, elevation, on_line)?;
    let still = tools_missing();
    if still.contains(&"ffmpeg") {
        bail!("err.audio_need_ffmpeg");
    }
    if !still.is_empty() {
        bail!("err.disc_need_cdrdao");
    }
    Ok(())
}

fn command(name: &str) -> Result<Command> {
    let p = tool(name).ok_or_else(|| anyhow!("err.audio_need_ffmpeg"))?;
    #[allow(unused_mut)]
    let mut c = Command::new(p);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    Ok(c)
}

/// Valeur d'une étiquette (title, artist…), quelle que soit la casse.
fn tag(v: &serde_json::Value, keys: &[&str]) -> String {
    let Some(map) = v.as_object() else { return String::new() };
    for k in keys {
        if let Some((_, val)) = map.iter().find(|(name, _)| name.eq_ignore_ascii_case(k)) {
            if let Some(s) = val.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                return s.to_string();
            }
        }
    }
    String::new()
}

/// Ce que dit ffprobe (JSON) → morceau. Erreurs : err.audio_drm (protégé, iTunes), err.audio_no_sound.
pub fn song_from_probe(path: &Path, json: &str) -> Result<Song> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|_| anyhow!("err.audio_unreadable: {}", path.display()))?;
    let streams = v["streams"].as_array().cloned().unwrap_or_default();
    // Musique protégée (achetée sur iTunes avant 2009…) : ffmpeg ne peut pas la lire.
    if streams.iter().any(|s| matches!(s["codec_tag_string"].as_str(), Some("drms" | "drmi" | "drac" | "p608"))) {
        bail!("err.audio_drm: {}", path.display());
    }
    let audio = streams.iter().find(|s| s["codec_type"] == "audio").ok_or_else(|| anyhow!("err.audio_no_sound: {}", path.display()))?;
    let video = streams.iter().any(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"].as_i64().unwrap_or(0) == 0);
    let num = |x: &serde_json::Value| x.as_str().and_then(|s| s.parse::<f64>().ok()).or_else(|| x.as_f64());
    let seconds = num(&v["format"]["duration"]).or_else(|| num(&audio["duration"])).filter(|s| *s > 0.0).ok_or_else(|| anyhow!("err.audio_unreadable: {}", path.display()))?;
    let tags = &v["format"]["tags"];
    let stags = &audio["tags"];
    let pick = |keys: &[&str]| {
        let t = tag(tags, keys);
        if t.is_empty() {
            tag(stags, keys)
        } else {
            t
        }
    };
    Ok(Song {
        path: path.to_string_lossy().into_owned(),
        name: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
        title: pick(&["title"]),
        artist: pick(&["artist", "album_artist", "performer", "author"]),
        album: pick(&["album"]),
        seconds,
        video,
    })
}

/// Lit un morceau (ou le son d'une vidéo).
pub fn song(path: &Path) -> Result<Song> {
    if !path.is_file() {
        bail!("err.disc_missing_file: {}", path.display());
    }
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if ext == "m4p" {
        bail!("err.audio_drm: {}", path.display());
    }
    let out = command("ffprobe")?.args(["-v", "error", "-print_format", "json", "-show_format", "-show_streams"]).arg(path).output()?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).to_lowercase();
        if err.contains("drm") || err.contains("encrypt") {
            bail!("err.audio_drm: {}", path.display());
        }
        bail!("err.audio_unreadable: {}", path.display());
    }
    song_from_probe(path, &String::from_utf8_lossy(&out.stdout))
}

/// Fichier de musique (ou vidéo) que TAMGA sait mettre sur un CD audio, d'après son extension.
pub fn is_music(p: &Path) -> bool {
    let e = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    MUSIC_EXT.contains(&e.as_str()) || VIDEO_EXT.contains(&e.as_str()) || e == "m4p"
}

/// Fichiers choisis : un dossier donne ses morceaux de musique (dans l'ordre des noms : « 01 … »,
/// « 02 … », sous-dossiers compris, comme les disques d'un album) ; les vidéos d'un dossier sont laissées.
pub fn expand(paths: &[PathBuf]) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        entries.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default());
        for p in entries {
            if p.is_dir() && depth < 3 {
                walk(&p, out, depth + 1);
            } else if p.is_file() && p.extension().map(|e| e.to_string_lossy().to_lowercase()).is_some_and(|e| MUSIC_EXT.contains(&e.as_str()) || e == "m4p") {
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

/// « out_time_us=12345678 » (avancement de ffmpeg) → secondes.
fn progress_seconds(line: &str) -> Option<f64> {
    let (k, v) = line.trim().split_once('=')?;
    match k {
        "out_time_us" | "out_time_ms" => v.trim().parse::<f64>().ok().map(|us| us / 1_000_000.0),
        _ => None,
    }
}

/// Convertit un morceau en musique de CD brute (44,1 kHz, 16 bits, stéréo, octet faible d'abord),
/// complétée jusqu'au bout du dernier secteur (4 secondes au moins). Rend les octets écrits.
pub fn decode(path: &Path, out: &Path, seconds: f64, progress: &dyn Fn(f64)) -> Result<u64> {
    let mut c = command("ffmpeg")?;
    c.args(["-nostdin", "-hide_banner", "-v", "error", "-nostats", "-y", "-i"]).arg(path);
    c.args(["-map", "0:a:0", "-vn", "-sn", "-dn", "-ac", "2", "-ar", "44100", "-c:a", "pcm_s16le", "-f", "s16le", "-progress", "pipe:2"]).arg(out);
    crate::disc::run_lines(c, &mut |l| {
        if let Some(s) = progress_seconds(l) {
            progress((s / seconds.max(0.1)).clamp(0.0, 1.0));
        }
    })
    .map_err(|e| anyhow!("err.audio_convert: {} — {}", path.display(), e.lines().last().unwrap_or("")))?;
    let len = std::fs::metadata(out)?.len();
    let want = len.div_ceil(SECTOR_BYTES).max(MIN_TRACK_SECTORS) * SECTOR_BYTES;
    if want > len {
        // Silence ajouté jusqu'au bout du secteur (Windows : il faut ouvrir en écriture, pas en ajout).
        let f = std::fs::OpenOptions::new().write(true).open(out)?;
        f.set_len(want)?;
    }
    progress(1.0);
    Ok(want)
}

/* ------------------------------------------------------------------ disque */

/// Le CD (pistes de musique) fait des morceaux convertis : la pause est un silence avant chaque morceau
/// (sauf le premier, qui a ses 2 secondes).
pub fn layout(raws: &[(PathBuf, u64)], pause: u32) -> crate::discimg::Layout {
    crate::discimg::audio_layout(raws, pause.min(MAX_PAUSE) as u64 * SECTORS_PER_SECOND)
}

/// Texte d'un CD-TEXT pour cdrdao : Latin-1 (accents français gardés), les autres lettres sans leur
/// accent (ş → s), échappé (\" \\ et \ooo), 80 caractères au plus.
pub fn cdtext_string(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars().take(80) {
        let mapped: String = match ch {
            'ş' => "s".into(),
            'Ş' => "S".into(),
            'ğ' => "g".into(),
            'Ğ' => "G".into(),
            'ı' => "i".into(),
            'İ' => "I".into(),
            'œ' => "oe".into(),
            'Œ' => "OE".into(),
            '‘' | '’' | 'ʼ' => "'".into(),
            '“' | '”' | '„' => "\"".into(),
            '–' | '—' => "-".into(),
            '…' => "...".into(),
            c => c.to_string(),
        };
        for c in mapped.chars() {
            let n = c as u32;
            if c == '"' || c == '\\' {
                out.push('\\');
                out.push(c);
            } else if (0x20..0x7f).contains(&n) {
                out.push(c);
            } else if (0xa0..=0xff).contains(&n) {
                out += &format!("\\{n:03o}");
            } else if !c.is_control() {
                out.push('?');
            }
        }
    }
    out.push('"');
    out
}

/// Ajoute le CD-TEXT au .toc de cdrdao : celui du disque après la première ligne, celui de chaque
/// morceau après sa ligne « TRACK AUDIO ».
pub fn add_cdtext(toc: &str, t: &CdText) -> String {
    let block = |title: &str, artist: &str, disc: bool| {
        let mut b = String::from("CD_TEXT {\n");
        if disc {
            b += "  LANGUAGE_MAP { 0 : EN }\n";
        }
        b += &format!("  LANGUAGE 0 {{\n    TITLE {}\n    PERFORMER {}\n  }}\n}}\n", cdtext_string(title), cdtext_string(artist));
        b
    };
    // Le CD-TEXT d'une piste vient après ses réglages (COPY, ISRC…) et avant son contenu (PREGAP, FILE…).
    let content = ["PREGAP", "FILE", "AUDIOFILE", "SILENCE", "ZERO", "DATAFILE", "START", "INDEX"];
    let mut out = String::new();
    let mut track = 0usize;
    let mut waiting = false;
    for (i, line) in toc.lines().enumerate() {
        let word = line.split_whitespace().next().unwrap_or("");
        if waiting && content.contains(&word) {
            let (title, artist) = t.tracks.get(track).cloned().unwrap_or_default();
            // Sans artiste pour un morceau : celui du disque.
            let artist = if artist.is_empty() { t.artist.clone() } else { artist };
            out += &block(&title, &artist, false);
            track += 1;
            waiting = false;
        }
        out += line;
        out.push('\n');
        if i == 0 {
            out += &block(&t.title, &t.artist, true);
        } else if line.trim() == "TRACK AUDIO" {
            waiting = true;
        }
    }
    out
}

/// Pourquoi ce CD ne peut pas être gravé (None : il peut l'être).
pub fn plan_problem(plan: &Plan) -> Option<&'static str> {
    if plan.songs.is_empty() {
        return Some("err.audio_nothing");
    }
    if plan.songs.len() > MAX_TRACKS {
        return Some("err.audio_too_many");
    }
    None
}

/// Morceaux déjà convertis (le dernier CD) : un essai suivi de la vraie gravure, ou plusieurs copies,
/// ne reconvertissent pas la musique.
struct Converted {
    key: Vec<(String, u64, u64)>,
    dir: tempfile::TempDir,
    raws: Vec<(PathBuf, u64)>,
}

static LAST: std::sync::Mutex<Option<Converted>> = std::sync::Mutex::new(None);

/// Ce qui identifie un morceau : chemin, taille, date.
fn key_of(paths: &[&str]) -> Vec<(String, u64, u64)> {
    paths
        .iter()
        .map(|p| {
            let m = std::fs::metadata(p).ok();
            let t = m.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
            (p.to_string(), m.map(|m| m.len()).unwrap_or(0), t)
        })
        .collect()
}

/// Grave un CD audio : chaque morceau converti (étape « prepare »), puis gravé d'un seul coup.
/// `progress(étape, pourcentage)` comme les autres gravures.
pub fn burn(id: &str, plan: &Plan, erase: bool, progress: &dyn Fn(&str, u32)) -> Result<()> {
    if let Some(k) = plan_problem(plan) {
        bail!("{k}");
    }
    if tool("ffmpeg").is_none() {
        bail!("err.audio_need_ffmpeg");
    }
    let songs: Vec<Song> = plan.songs.iter().map(|s| song(Path::new(&s.path))).collect::<Result<_>>()?;
    let seconds: Vec<f64> = songs.iter().map(|s| s.seconds).collect();
    let sectors = total_sectors(&seconds, plan.pause);
    crate::vlog!("graveur", "CD audio : {} morceau(x), {} secteurs, pause {} s, CD-TEXT : {}", songs.len(), sectors, plan.pause, plan.cdtext);
    crate::disc::audio_check(id, sectors, erase)?;
    let key = key_of(&plan.songs.iter().map(|s| s.path.as_str()).collect::<Vec<_>>());
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.as_ref().is_none_or(|c| c.key != key || c.raws.iter().any(|(p, _)| !p.is_file())) {
        *last = None;
        // Conversion : dans le cache de l'utilisateur (« /tmp » est souvent en mémoire ; 80 min = 850 Mo).
        let base = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("tamga");
        std::fs::create_dir_all(&base)?;
        let dir = tempfile::Builder::new().prefix("cd-audio-").tempdir_in(base)?;
        let total: f64 = seconds.iter().sum::<f64>().max(0.1);
        let mut done = 0.0;
        let mut raws = Vec::new();
        progress("prepare", 0);
        for (i, s) in songs.iter().enumerate() {
            let out = dir.path().join(format!("morceau-{:02}.pcm", i + 1));
            let bytes = decode(Path::new(&s.path), &out, s.seconds, &|f| progress("prepare", (((done + f * s.seconds) / total) * 100.0).min(99.0) as u32))?;
            done += s.seconds;
            raws.push((out, bytes));
        }
        *last = Some(Converted { key, dir, raws });
    }
    progress("prepare", 100);
    let c = last.as_ref().expect("conversion faite");
    let _ = c.dir.path();
    let layout = layout(&c.raws, plan.pause);
    crate::disc::burn_audio(id, &layout, plan.cd_text().as_ref(), erase, progress)
}

/// Oublie la musique convertie (place libérée dans le cache).
pub fn forget() {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes() {
        assert_eq!(song_sectors(60.0), 4500);
        assert_eq!(song_sectors(1.0), 300, "4 secondes au moins");
        assert_eq!(song_sectors(200.01), 15001);
        assert_eq!(total_sectors(&[], 2), 0);
        assert_eq!(total_sectors(&[60.0, 60.0, 60.0], 2), 150 + 3 * 4500 + 2 * 150);
        assert_eq!(total_sectors(&[60.0, 60.0], 0), 150 + 9000);
        assert_eq!(total_sectors(&[60.0, 60.0], 99), 150 + 9000 + 750, "10 secondes au plus");
        // Près de 80 minutes tiennent sur un CD de 700 Mo (360 000 secteurs, 2 secondes de début comprises).
        assert!(total_sectors(&[4797.0], 0) <= 360_000);
    }

    #[test]
    fn probe_json() {
        let p = Path::new("/m/01 Été.flac");
        let j = r#"{"streams":[{"codec_type":"audio","codec_name":"flac","duration":"215.4"},{"codec_type":"video","codec_name":"mjpeg","disposition":{"attached_pic":1}}],
                   "format":{"duration":"215.400000","tags":{"TITLE":"Été indien","ARTIST":"Joe Dassin","ALBUM":"Joe Dassin"}}}"#;
        let s = song_from_probe(p, j).unwrap();
        assert_eq!((s.title.as_str(), s.artist.as_str(), s.album.as_str(), s.name.as_str()), ("Été indien", "Joe Dassin", "Joe Dassin", "01 Été"));
        assert!(!s.video, "une pochette n'est pas une vidéo");
        assert!((s.seconds - 215.4).abs() < 0.01);
        let v = r#"{"streams":[{"codec_type":"video","codec_name":"h264"},{"codec_type":"audio","codec_name":"aac","tags":{"title":"Son"}}],"format":{"duration":"61"}}"#;
        let s = song_from_probe(Path::new("/v/film.mp4"), v).unwrap();
        assert!(s.video);
        assert_eq!(s.title, "Son");
        let drm = r#"{"streams":[{"codec_type":"audio","codec_name":"none","codec_tag_string":"drms"}],"format":{"duration":"200"}}"#;
        assert!(song_from_probe(Path::new("/m/a.m4a"), drm).unwrap_err().to_string().starts_with("err.audio_drm"));
        let mute = r#"{"streams":[{"codec_type":"video","codec_name":"h264"}],"format":{"duration":"20"}}"#;
        assert!(song_from_probe(Path::new("/v/muet.mp4"), mute).unwrap_err().to_string().starts_with("err.audio_no_sound"));
        assert_eq!(progress_seconds("out_time_us=12500000"), Some(12.5));
        assert_eq!(progress_seconds("progress=continue"), None);
    }

    #[test]
    fn cdtext() {
        assert_eq!(cdtext_string("Café \"noir\""), "\"Caf\\351 \\\"noir\\\"\"");
        assert_eq!(cdtext_string("Barış Manço — Dönence"), "\"Baris Man\\347o - D\\366nence\"");
        assert_eq!(cdtext_string("東京"), "\"??\"");
        let toc = "CD_DA\n\nTRACK AUDIO\nNO COPY\nFILE \"a.pcm\" #0 0 01:00:00\n\nTRACK AUDIO\nPREGAP 00:02:00\nFILE \"b.pcm\" #0 0 01:00:00\n";
        let t = CdText { title: "Mon CD".into(), artist: "Moi".into(), tracks: vec![("Un".into(), "".into()), ("Deux".into(), "Toi".into())] };
        let out = add_cdtext(toc, &t);
        assert!(out.starts_with("CD_DA\nCD_TEXT {\n  LANGUAGE_MAP { 0 : EN }\n  LANGUAGE 0 {\n    TITLE \"Mon CD\"\n    PERFORMER \"Moi\""), "{out}");
        assert!(out.contains("TRACK AUDIO\nNO COPY\nCD_TEXT {\n  LANGUAGE 0 {\n    TITLE \"Un\"\n    PERFORMER \"Moi\"\n  }\n}\nFILE"), "{out}");
        assert!(out.contains("TITLE \"Deux\"\n    PERFORMER \"Toi\"\n  }\n}\nPREGAP"), "{out}");
        assert!(out.contains("TITLE \"Deux\"\n    PERFORMER \"Toi\""), "{out}");
        let plan = Plan { songs: vec![PlanSong { path: "a".into(), title: "".into(), artist: "".into() }], pause: 2, title: "".into(), artist: "".into(), cdtext: true };
        assert_eq!(plan.cd_text(), None, "rien à écrire");
        assert_eq!(plan_problem(&Plan::default()), Some("err.audio_nothing"));
    }

    /// Un CD audio gravé « pour de faux » : un disque fichier présenté comme un CD-R, et un faux cdrdao
    /// qui garde ses arguments et le .toc (CD-TEXT, pauses), relu par le vrai cdrdao.
    #[cfg(unix)]
    fn burn_with_fake_cdrdao(dir: &Path) {
        use std::os::unix::fs::PermissionsExt;
        let real = crate::distro::which("cdrdao").unwrap();
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let fake = bin.join("cdrdao");
        let log = dir.join("cdrdao.txt");
        std::fs::write(
            &fake,
            format!(
                "#!/bin/sh\necho \"$@\" > '{log}'\nfor a; do last=\"$a\"; done\ncp \"$last\" '{log}.toc'\n'{real}' show-toc \"$last\" >/dev/null 2>&1 || exit 3\necho 'Wrote 1 of 2 MB (Buffers 100%  97%).' >&2\necho 'Wrote 2 of 2 MB (Buffers 99%  98%).' >&2\n",
                log = log.display(),
                real = real
            ),
        )
        .unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let disc = dir.join("cd.img");
        std::fs::File::create(&disc).unwrap().set_len(20 * 1024 * 1024).unwrap();
        let id = format!("stdio:{}", disc.display());
        let songs: Vec<PlanSong> = ["son0.flac", "son1.ogg"].iter().filter(|n| dir.join(n).is_file()).map(|n| PlanSong { path: dir.join(n).to_string_lossy().into(), title: format!("Titre {n}"), artist: String::new() }).collect();
        let plan = Plan { songs, pause: 3, title: "Été".into(), artist: "Barış".into(), cdtext: true };
        let old_path = std::env::var("PATH").unwrap_or_default();
        // SAFETY : seul ce test change PATH (le faux cdrdao passe devant) et TAMGA_DISC_TEST_KIND (pour ce
        // seul fichier) ; les autres tests n'en dépendent pas.
        unsafe {
            std::env::set_var("PATH", format!("{}:{old_path}", bin.display()));
            std::env::set_var("TAMGA_DISC_TEST_KIND", format!("CD-R:{}", disc.display()));
        }
        let seen = std::sync::Mutex::new(Vec::new());
        let r = crate::disc::with_options(crate::disc::BurnOptions { speed: Some(1764), simulate: true, verify: false }, || burn(&id, &plan, false, &|s, p| seen.lock().unwrap().push((s.to_string(), p))));
        unsafe {
            std::env::set_var("PATH", &old_path);
            std::env::remove_var("TAMGA_DISC_TEST_KIND");
        }
        r.unwrap();
        forget();
        let args = std::fs::read_to_string(&log).unwrap();
        assert!(args.contains("--speed 10") && args.contains("--simulate") && !args.contains("--eject"), "{args}");
        let toc = std::fs::read_to_string(format!("{}.toc", log.display())).unwrap();
        assert!(toc.starts_with("CD_DA\nCD_TEXT {") && toc.contains("TITLE \"\\311t\\351\"") && toc.contains("PERFORMER \"Baris\""), "{toc}");
        assert!(toc.contains("PREGAP 00:03:00") && toc.contains("TITLE \"Titre son1.ogg\""), "{toc}");
        let seen = seen.lock().unwrap();
        assert!(seen.iter().any(|(s, _)| s == "prepare"), "{seen:?}");
        assert!(seen.iter().any(|(s, _)| s.starts_with("live 99 98")), "{seen:?}");
    }

    #[cfg(not(unix))]
    fn burn_with_fake_cdrdao(_: &Path) {}

    /// Avec ffmpeg : des sons de toutes sortes convertis en musique de CD, à la bonne longueur ; le .toc
    /// (avec CD-TEXT) lu par cdrdao.
    #[test]
    fn decode_and_toc() {
        if tool("ffmpeg").is_none() || tool("ffprobe").is_none() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let mut raws = Vec::new();
        for (i, (ext, codec, secs)) in [("flac", "flac", 3.0), ("ogg", "libvorbis", 5.0), ("wav", "pcm_s24le", 6.5), ("m4a", "aac", 5.2)].iter().enumerate() {
            let src = d.path().join(format!("son{i}.{ext}"));
            let ok = Command::new(tool("ffmpeg").unwrap())
                .args(["-v", "error", "-f", "lavfi", "-i"])
                .arg(format!("sine=frequency={}:sample_rate=48000:duration={secs}", 440 + i * 100))
                .args(["-ac", "1", "-c:a", codec, "-metadata", &format!("title=Morceau {i}"), "-metadata", "artist=Essai"])
                .arg(&src)
                .status()
                .unwrap()
                .success();
            if !ok {
                continue; // encodeur absent de ce ffmpeg
            }
            let s = song(&src).unwrap();
            assert_eq!(s.title, format!("Morceau {i}"));
            assert_eq!(s.artist, "Essai");
            assert!((s.seconds - secs).abs() < 0.2, "{s:?}");
            let out = d.path().join(format!("p{i}.pcm"));
            let bytes = decode(&src, &out, s.seconds, &|_| {}).unwrap();
            assert_eq!(bytes % SECTOR_BYTES, 0);
            assert_eq!(std::fs::metadata(&out).unwrap().len(), bytes);
            assert_eq!(bytes / SECTOR_BYTES, song_sectors(s.seconds).max(bytes / SECTOR_BYTES), "{secs} s");
            assert!((bytes / SECTOR_BYTES) as f64 >= (secs * 75.0).floor());
            raws.push((out, bytes));
        }
        assert!(raws.len() >= 2);
        let l = layout(&raws, 2);
        assert_eq!(l.tracks.len(), raws.len());
        let secs: u64 = raws.iter().map(|(_, b)| b / SECTOR_BYTES).sum();
        assert_eq!(l.sectors(), secs + (raws.len() as u64 - 1) * 150);
        if crate::distro::which("cdrdao").is_some() {
            let p = crate::discimg::prepare_cdrdao(&l).unwrap();
            let t = CdText { title: "Été à Metz".into(), artist: "Barış".into(), tracks: (0..raws.len()).map(|i| (format!("Morceau {i}"), String::new())).collect() };
            let toc = add_cdtext(&std::fs::read_to_string(&p.toc).unwrap(), &t);
            std::fs::write(&p.toc, &toc).unwrap();
            let o = Command::new("cdrdao").arg("show-toc").arg(&p.toc).output().unwrap();
            let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
            // cdrdao lit le .toc (CD-TEXT compris) sans erreur ; il n'affiche pas le CD-TEXT.
            assert!(o.status.success() && !text.contains("ERROR"), "{text}\n{toc}");
            assert!(toc.contains("TITLE \"Morceau 1\"") && toc.contains("PERFORMER \"Baris\""), "{toc}");
            assert!(text.contains("PREGAP 00:02:00"), "{text}");
        }
        // Une vidéo : son son.
        let vid = d.path().join("film.mkv");
        let ok = Command::new(tool("ffmpeg").unwrap())
            .args(["-v", "error", "-f", "lavfi", "-i", "testsrc=size=160x120:rate=10:duration=4", "-f", "lavfi", "-i", "sine=duration=4", "-shortest"])
            .arg(&vid)
            .status()
            .unwrap()
            .success();
        if ok {
            let s = song(&vid).unwrap();
            assert!(s.video);
            assert!(decode(&vid, &d.path().join("v.pcm"), s.seconds, &|_| {}).unwrap() >= MIN_TRACK_SECTORS * SECTOR_BYTES);
        }
        // Gravure jusqu'à cdrdao (un faux cdrdao note ce qu'il reçoit ; le vrai relit le .toc).
        if crate::distro::which("cdrdao").is_some() && crate::distro::which("xorriso").is_some() && !cfg!(windows) {
            burn_with_fake_cdrdao(d.path());
        }
        // Pas un son : refusé clairement.
        let txt = d.path().join("lettre.mp3");
        std::fs::write(&txt, b"pas de musique").unwrap();
        assert!(song(&txt).unwrap_err().to_string().starts_with("err.audio_unreadable"));
    }
}
