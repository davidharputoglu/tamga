//! Mettre à jour ses AppImage. Beaucoup d'AppImage disent elles-mêmes où paraissent leurs nouvelles
//! versions (section ELF « .upd_info » : « zsync|… » ou « gh-releases-zsync|… ») ; pour les autres,
//! l'utilisateur peut donner l'adresse du projet GitHub. TAMGA compare l'empreinte du fichier avec
//! celle de la dernière version, télécharge la nouvelle, la vérifie, la met à la place de l'ancienne
//! (même dossier, même nom : le raccourci du menu marche toujours) et garde l'ancienne de côté, jusqu'à
//! ce qu'on la mette à la Corbeille — ou qu'on y revienne.
//!
//! Updating one's AppImages: the update information embedded in the AppImage (or a GitHub project
//! given by the user) tells where new versions appear; the new file is checked, put in place of the
//! old one (same folder, same name), and the old one is kept aside until it is sent to the Trash.

use crate::follow::Net;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha1::{Digest as _, Sha1};
use sha2::Sha256;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Où paraissent les nouvelles versions d'une AppImage.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UpdateSource {
    /// « zsync|https://…/App-x86_64.AppImage.zsync »
    Zsync { url: String },
    /// « gh-releases-zsync|propriétaire|projet|latest|App-*-x86_64.AppImage.zsync »
    GithubZsync { repo: String, tag: String, pattern: String },
    /// Projet GitHub donné par l'utilisateur : sa dernière version, le fichier qui ressemble au nom actuel.
    Github { repo: String },
}

/// Comprend les informations de mise à jour d'une AppImage (format de l'AppImage, type 2).
pub fn parse_update_info(s: &str) -> Option<UpdateSource> {
    let s = s.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    let parts: Vec<&str> = s.split('|').collect();
    match parts.first().copied()? {
        "zsync" if parts.len() >= 2 && parts[1].starts_with("https://") => Some(UpdateSource::Zsync { url: parts[1].to_string() }),
        "gh-releases-zsync" if parts.len() >= 5 => Some(UpdateSource::GithubZsync { repo: format!("{}/{}", parts[1], parts[2]), tag: parts[3].to_string(), pattern: parts[4].to_string() }),
        _ => None,
    }
}

/// Lit les informations de mise à jour (section ELF « .upd_info ») sans lancer l'AppImage.
pub fn read_update_info(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    // Le programme de démarrage (« runtime ») est petit : les en-têtes ELF sont dans le premier Mio.
    let mut head = Vec::new();
    (&mut f).take(4 * 1024 * 1024).read_to_end(&mut head).ok()?;
    let elf = goblin::elf::Elf::parse(&head).ok()?;
    for sh in &elf.section_headers {
        if elf.shdr_strtab.get_at(sh.sh_name) == Some(".upd_info") {
            let (o, n) = (sh.sh_offset as usize, sh.sh_size as usize);
            let bytes = head.get(o..o.checked_add(n)?)?;
            let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
            let text = String::from_utf8_lossy(&bytes[..end]).trim().to_string();
            return (!text.is_empty()).then_some(text);
        }
    }
    None
}

/// Une AppImage de cet ordinateur.
#[derive(Clone, Debug, Serialize)]
pub struct AppImage {
    pub path: String,
    pub file: String,
    pub folder: String,
    /// Nom du programme (fichier .desktop de l'AppImage, sinon nom du fichier).
    pub name: String,
    /// Version (« X-AppImage-Version » du .desktop, sinon lue dans le nom du fichier).
    pub version: String,
    pub size: u64,
    /// Où paraissent ses nouvelles versions (None : TAMGA ne le sait pas).
    pub source: Option<UpdateSource>,
    /// Ancienne version gardée de côté après une mise à jour (pour y revenir ou la mettre à la Corbeille).
    pub backup: Option<String>,
    /// Signée par son éditeur (signature intégrée) : nom et empreinte de la clé.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signer_fp: Option<String>,
}

/// Nom et version lus dans le fichier .desktop de l'AppImage.
fn desktop_of(path: &Path) -> Option<(String, String)> {
    use backhand::{FilesystemReader, InnerNode};
    let off = crate::appimage::squashfs_offset(path).ok()?;
    let fs = FilesystemReader::from_reader_with_offset(std::io::BufReader::new(std::fs::File::open(path).ok()?), off).ok()?;
    let node = fs.files().find(|n| {
        let p = n.fullpath.to_string_lossy();
        let rel = p.trim_start_matches('/');
        !rel.contains('/') && rel.ends_with(".desktop")
    })?;
    let InnerNode::File(f) = &node.inner else { return None };
    let mut v = Vec::new();
    fs.file(f).reader().read_to_end(&mut v).ok()?;
    let d = crate::appimage::desktop_fields(&String::from_utf8_lossy(&v));
    Some((d.get("Name").cloned().unwrap_or_default(), d.get("X-AppImage-Version").cloned().unwrap_or_default()))
}

/// « Hyper-3.4.1.AppImage » → (« Hyper », « 3.4.1 »).
pub fn name_version_of_file(file: &str) -> (String, String) {
    let stem = file.trim_end_matches(".AppImage").trim_end_matches(".appimage");
    let mut stem = stem.to_string();
    for suffix in ["x86_64", "x86-64", "amd64", "aarch64", "arm64", "armhf", "i686", "linux", "x64"] {
        for sep in ['-', '_', '.'] {
            let s = format!("{sep}{suffix}");
            if stem.to_lowercase().ends_with(&s) {
                stem.truncate(stem.len() - s.len());
            }
        }
    }
    match stem.char_indices().find(|(i, c)| (*c == '-' || *c == '_') && stem[i + 1..].starts_with(|d: char| d.is_ascii_digit() || d == 'v')) {
        Some((i, _)) => (stem[..i].to_string(), stem[i + 1..].trim_start_matches('v').to_string()),
        None => (stem.clone(), String::new()),
    }
}

/* ------------------------------------------------------------------ réglages */

/// Réglages : dossiers ajoutés, projets donnés pour les AppImage qui ne disent rien, anciennes versions.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub folders: Vec<PathBuf>,
    /// Chemin d'une AppImage → où paraissent ses nouvelles versions (donné par l'utilisateur).
    #[serde(default)]
    pub sources: BTreeMap<String, UpdateSource>,
    /// Chemin d'une AppImage → son ancienne version gardée de côté.
    #[serde(default)]
    pub backups: BTreeMap<String, String>,
    /// L'ancienne version part à la Corbeille toute seule quand la nouvelle a démarré.
    #[serde(default)]
    pub auto_remove_old: bool,
}

fn settings_file() -> PathBuf {
    crate::prefs::path().parent().map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir).join("appimages.json")
}

pub fn load_settings() -> Settings {
    std::fs::read(settings_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save_settings(s: &Settings) -> Result<()> {
    let f = settings_file();
    if let Some(d) = f.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(&f, serde_json::to_vec_pretty(s)?)?;
    Ok(())
}

/// Dossier où les anciennes versions attendent (hors des dossiers surveillés par AppImageLauncher).
fn backup_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(std::env::temp_dir).join("tamga").join("appimages-anciennes")
}

/* ------------------------------------------------------------------ liste */

/// Toutes les AppImage des dossiers habituels et ajoutés, avec ce qu'on sait de leurs mises à jour.
pub fn list(s: &Settings) -> Vec<AppImage> {
    let mut v: Vec<AppImage> = crate::appimages::list(&s.folders).iter().map(|p| describe(p, s)).collect();
    v.sort_by_key(|a| a.name.to_lowercase());
    v
}

pub fn describe(p: &Path, s: &Settings) -> AppImage {
    let key = p.to_string_lossy().to_string();
    let file = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (fname, fversion) = name_version_of_file(&file);
    let (dname, dversion) = desktop_of(p).unwrap_or_default();
    let source = s.sources.get(&key).cloned().or_else(|| read_update_info(p).as_deref().and_then(parse_update_info));
    let signed = crate::appimage::signed_by(p);
    AppImage {
        path: key.clone(),
        folder: p.parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
        name: if dname.is_empty() { fname } else { dname },
        version: if dversion.is_empty() { fversion } else { dversion },
        size: std::fs::metadata(p).map(|m| m.len()).unwrap_or(0),
        source,
        backup: s.backups.get(&key).filter(|b| Path::new(b).exists()).cloned(),
        signer: signed.as_ref().map(|x| x.0.clone()),
        signer_fp: signed.map(|x| x.1),
        file,
    }
}

/* ------------------------------------------------------------------ nouvelles versions */

/// Résultat de la recherche d'une nouvelle version.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Check {
    pub path: String,
    /// « up_to_date », « available », « no_source » (TAMGA ne sait pas où chercher), « error ».
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha1: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// En-tête d'un fichier .zsync : nom, taille, adresse et SHA-1 du fichier complet.
#[derive(Debug, Default, PartialEq)]
pub struct ZsyncHead {
    pub filename: String,
    pub length: Option<u64>,
    pub url: String,
    pub sha1: String,
}

pub fn parse_zsync_head(bytes: &[u8]) -> Option<ZsyncHead> {
    let mut h = ZsyncHead::default();
    for line in bytes.split(|b| *b == b'\n') {
        if line.is_empty() {
            break;
        }
        let l = String::from_utf8_lossy(line);
        let Some((k, v)) = l.split_once(':') else { continue };
        let v = v.trim();
        match k.trim() {
            "Filename" => h.filename = v.to_string(),
            "Length" => h.length = v.parse().ok(),
            "URL" => h.url = v.to_string(),
            "SHA-1" => h.sha1 = v.to_ascii_lowercase(),
            _ => {}
        }
    }
    (!h.sha1.is_empty()).then_some(h)
}

/// Adresse relative (« App.AppImage ») ou complète, depuis l'adresse du fichier .zsync.
pub fn join_url(base: &str, rel: &str) -> String {
    if rel.starts_with("https://") || rel.starts_with("http://") {
        return rel.to_string();
    }
    if let Some(r) = rel.strip_prefix('/') {
        let root_end = base.find("://").map(|i| i + 3).and_then(|i| base[i..].find('/').map(|j| i + j)).unwrap_or(base.len());
        return format!("{}/{r}", &base[..root_end]);
    }
    match base.rfind('/') {
        Some(i) => format!("{}/{rel}", &base[..i]),
        None => rel.to_string(),
    }
}

/// « App-*-x86_64.AppImage.zsync » : « * » remplace n'importe quels caractères, « ? » un seul.
pub fn glob_match(pattern: &str, name: &str) -> bool {
    fn m(p: &[char], n: &[char]) -> bool {
        match (p.first(), n.first()) {
            (None, None) => true,
            (Some('*'), _) => m(&p[1..], n) || (!n.is_empty() && m(p, &n[1..])),
            (Some('?'), Some(_)) => m(&p[1..], &n[1..]),
            (Some(a), Some(b)) => a == b && m(&p[1..], &n[1..]),
            _ => false,
        }
    }
    let p: Vec<char> = pattern.chars().collect();
    let n: Vec<char> = name.chars().collect();
    m(&p, &n)
}

/// SHA-1 et SHA-256 d'un fichier.
pub fn hashes(path: &Path) -> Result<(String, String)> {
    let mut f = std::fs::File::open(path)?;
    let (mut a, mut b) = (Sha1::new(), Sha256::new());
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        a.update(&buf[..n]);
        b.update(&buf[..n]);
    }
    Ok((hex::encode(a.finalize()), hex::encode(b.finalize())))
}

/// Fichier d'une version GitHub qui ressemble le plus à l'AppImage actuelle (même nom une fois les
/// chiffres enlevés, sinon une AppImage pour ce processeur).
pub fn pick_asset<'a>(assets: &'a [serde_json::Value], current_file: &str, arch: &str) -> Option<&'a serde_json::Value> {
    let shape = |s: &str| s.to_ascii_lowercase().chars().filter(|c| !c.is_ascii_digit() && *c != '.' && *c != '-' && *c != '_').collect::<String>();
    let appimages: Vec<&serde_json::Value> = assets.iter().filter(|a| a["name"].as_str().is_some_and(crate::appimages::is_appimage_name)).collect();
    let want = shape(current_file);
    if let Some(a) = appimages.iter().find(|a| shape(a["name"].as_str().unwrap_or("")) == want) {
        return Some(a);
    }
    let arch_words: &[&str] = match arch {
        "aarch64" => &["aarch64", "arm64"],
        "armv7l" | "armhf" => &["armhf", "armv7"],
        _ => &["x86_64", "amd64", "x64"],
    };
    let others: &[&str] = &["aarch64", "arm64", "armhf", "armv7", "i386", "i686", "x86_64", "amd64"];
    appimages
        .iter()
        .find(|a| {
            let n = a["name"].as_str().unwrap_or("").to_ascii_lowercase();
            arch_words.iter().any(|w| n.contains(w))
        })
        .or_else(|| appimages.iter().find(|a| {
            let n = a["name"].as_str().unwrap_or("").to_ascii_lowercase();
            !others.iter().any(|w| n.contains(w))
        }))
        .copied()
}

fn release_of(net: &Net, repo: &str, tag: &str) -> Result<serde_json::Value> {
    if tag.is_empty() || tag == "latest" {
        return crate::follow::github_release(net, repo);
    }
    let b = net.get(&format!("https://api.github.com/repos/{repo}/releases/tags/{tag}"))?;
    Ok(serde_json::from_slice(&b)?)
}

/// Cherche s'il y a une nouvelle version de cette AppImage.
pub fn check(net: &Net, a: &AppImage, sys: &crate::distro::SystemInfo) -> Check {
    let mut c = Check { path: a.path.clone(), status: "no_source".into(), version: None, url: None, sha1: None, sha256: None, size: None, error: None };
    let Some(src) = &a.source else { return c };
    let r = (|| -> Result<Check> {
        let (local_sha1, local_sha256) = hashes(Path::new(&a.path))?;
        let mut c = c.clone();
        match src {
            UpdateSource::Zsync { url } => {
                let z = parse_zsync_head(&net.get(url)?).context("err.appimage_zsync")?;
                c.url = Some(join_url(url, if z.url.is_empty() { &z.filename } else { &z.url }));
                c.size = z.length;
                c.status = if z.sha1 == local_sha1 { "up_to_date" } else { "available" }.into();
                c.version = Some(name_version_of_file(&z.filename).1).filter(|v| !v.is_empty());
                c.sha1 = Some(z.sha1);
            }
            UpdateSource::GithubZsync { repo, tag, pattern } => {
                let rel = release_of(net, repo, tag)?;
                let assets = rel["assets"].as_array().cloned().unwrap_or_default();
                let zs = assets.iter().find(|x| x["name"].as_str().is_some_and(|n| glob_match(pattern, n))).context("err.follow_no_asset")?;
                let zurl = zs["browser_download_url"].as_str().unwrap_or("").to_string();
                let z = parse_zsync_head(&net.get(&zurl)?).context("err.appimage_zsync")?;
                // Le fichier lui-même : celui nommé dans le .zsync, sinon le nom du .zsync sans « .zsync ».
                let target = if z.filename.is_empty() { zs["name"].as_str().unwrap_or("").trim_end_matches(".zsync").to_string() } else { z.filename.clone() };
                let asset = assets.iter().find(|x| x["name"].as_str() == Some(target.as_str()));
                c.url = asset.and_then(|x| x["browser_download_url"].as_str().map(str::to_string)).or_else(|| Some(join_url(&zurl, if z.url.is_empty() { &target } else { &z.url })));
                c.size = z.length;
                c.status = if z.sha1 == local_sha1 { "up_to_date" } else { "available" }.into();
                c.version = rel["tag_name"].as_str().map(crate::sourcefetch::version_of_tag).filter(|v| !v.is_empty());
                c.sha1 = Some(z.sha1);
            }
            UpdateSource::Github { repo } => {
                let rel = crate::follow::github_release(net, repo)?;
                let assets = rel["assets"].as_array().cloned().unwrap_or_default();
                let asset = pick_asset(&assets, &a.file, &sys.arch).context("err.follow_no_asset")?;
                c.url = asset["browser_download_url"].as_str().map(str::to_string);
                c.size = asset["size"].as_u64();
                let digest = asset["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(str::to_ascii_lowercase);
                let tag_version = rel["tag_name"].as_str().map(crate::sourcefetch::version_of_tag).unwrap_or_default();
                let same = match &digest {
                    Some(d) => *d == local_sha256,
                    // Sans empreinte publiée : même nom de fichier, ou même version.
                    None => asset["name"].as_str() == Some(a.file.as_str()) || (!a.version.is_empty() && crate::follow::version_cmp(&a.version, &tag_version) != std::cmp::Ordering::Less),
                };
                c.status = if same { "up_to_date" } else { "available" }.into();
                c.version = Some(tag_version).filter(|v| !v.is_empty());
                c.sha256 = digest;
            }
        }
        Ok(c)
    })();
    match r {
        Ok(x) => x,
        Err(e) => {
            c.status = "error".into();
            c.error = Some(format!("{e:#}"));
            c
        }
    }
}

/* ------------------------------------------------------------------ mise à jour */

/// Télécharge la nouvelle version, la vérifie, garde l'ancienne de côté et met la nouvelle à sa place
/// (même chemin). Retourne le chemin de l'ancienne version.
pub fn update(net: &Net, a: &AppImage, c: &Check, progress: &dyn Fn(u64, Option<u64>)) -> Result<String> {
    let Some(url) = &c.url else { bail!("err.follow_no_asset") };
    if !url.starts_with("https://") {
        bail!("err.follow_not_https");
    }
    let path = PathBuf::from(&a.path);
    let dir = path.parent().context("dossier")?.to_path_buf();
    let part = dir.join(format!(".{}.tamga-part", a.file));
    let (sha256, _, _) = net.download(url, &part, progress)?;
    let check_hash = || -> Result<()> {
        if let Some(want) = &c.sha256 {
            if *want != sha256 {
                bail!("err.follow_bad_hash");
            }
        }
        if let Some(want) = &c.sha1 {
            if *want != hashes(&part)?.0 {
                bail!("err.follow_bad_hash");
            }
        }
        // Une AppImage : un programme ELF suivi d'un système de fichiers SquashFS.
        crate::appimage::squashfs_offset(&part).map_err(|_| anyhow::anyhow!("err.appimage_bad"))?;
        // Signature intégrée : vérifiée. L'ancienne version était signée : la nouvelle doit l'être par la
        // même clé (sinon quelqu'un d'autre que l'éditeur aurait pu la fabriquer).
        let new_sig = crate::appimage::signature(&part)?;
        if let Some(n) = &new_sig {
            if !n.valid {
                bail!("err.appimage_bad_signature");
            }
        }
        if let Some(old_fp) = &a.signer_fp {
            match &new_sig {
                Some(n) if same_key(&n.fingerprint, old_fp) => {}
                Some(_) => bail!("err.appimage_other_key"),
                None => bail!("err.appimage_unsigned_now"),
            }
        }
        Ok(())
    };
    if let Err(e) = check_hash() {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    // Mêmes droits que l'ancienne (exécutable).
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).map(|m| m.permissions().mode()).unwrap_or(0o755) | 0o100;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(mode & 0o7777))?;
    }
    // L'ancienne de côté, hors des dossiers surveillés ; puis la nouvelle à sa place.
    let bdir = backup_dir();
    std::fs::create_dir_all(&bdir)?;
    let stamp = crate::follow::now();
    let backup = bdir.join(format!("{stamp}-{}", a.file));
    move_file(&path, &backup)?;
    if let Err(e) = std::fs::rename(&part, &path) {
        let _ = move_file(&backup, &path);
        let _ = std::fs::remove_file(&part);
        return Err(e.into());
    }
    let mut s = load_settings();
    // Une ancienne version plus ancienne encore : à la Corbeille (on n'en garde qu'une).
    if let Some(old) = s.backups.insert(a.path.clone(), backup.to_string_lossy().into_owned()) {
        if Path::new(&old).exists() {
            let _ = trash(Path::new(&old));
        }
    }
    save_settings(&s)?;
    Ok(backup.to_string_lossy().into_owned())
}

/// Même clé : empreintes égales, ou l'une est l'identifiant (fin de l'empreinte) de l'autre.
fn same_key(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_ascii_uppercase(), b.to_ascii_uppercase());
    !a.is_empty() && !b.is_empty() && (a == b || (a.len() >= 16 && b.ends_with(&a)) || (b.len() >= 16 && a.ends_with(&b)))
}

/// Déplace un fichier, même vers un autre disque.
fn move_file(from: &Path, to: &Path) -> Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    std::fs::copy(from, to).with_context(|| to.display().to_string())?;
    std::fs::remove_file(from)?;
    Ok(())
}

/// Revient à l'ancienne version : elle reprend sa place, la nouvelle est mise de côté à son tour.
pub fn restore(path: &str) -> Result<()> {
    let mut s = load_settings();
    let backup = s.backups.get(path).cloned().context("err.appimage_no_backup")?;
    let p = Path::new(path);
    let tmp = p.with_file_name(format!(".{}.tamga-echange", p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
    move_file(p, &tmp)?;
    move_file(Path::new(&backup), p)?;
    move_file(&tmp, Path::new(&backup))?;
    s.backups.insert(path.to_string(), backup);
    save_settings(&s)
}

/// Met l'ancienne version à la Corbeille.
pub fn remove_old(path: &str) -> Result<()> {
    let mut s = load_settings();
    if let Some(b) = s.backups.remove(path) {
        if Path::new(&b).exists() {
            trash(Path::new(&b))?;
        }
    }
    save_settings(&s)
}

/// Met un fichier à la Corbeille (spécification freedesktop : on peut l'y reprendre).
pub fn trash(p: &Path) -> Result<()> {
    if crate::distro::which("gio").is_some() && std::process::Command::new("gio").arg("trash").arg(p).status().map(|s| s.success()).unwrap_or(false) {
        return Ok(());
    }
    let base = dirs::data_dir().context("data")?.join("Trash");
    let (files, info) = (base.join("files"), base.join("info"));
    std::fs::create_dir_all(&files)?;
    std::fs::create_dir_all(&info)?;
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "fichier".into());
    let mut target = name.clone();
    let mut i = 1;
    while files.join(&target).exists() || info.join(format!("{target}.trashinfo")).exists() {
        i += 1;
        target = format!("{name}.{i}");
    }
    let date = std::process::Command::new("date").arg("+%Y-%m-%dT%H:%M:%S").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let full = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let enc: String = full.to_string_lossy().bytes().map(|b| if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    std::fs::write(info.join(format!("{target}.trashinfo")), format!("[Trash Info]\nPath={enc}\nDeletionDate={date}\n"))?;
    move_file(p, &files.join(&target))
}

/// Lance une AppImage pour l'essayer. Retourne vrai si elle a démarré (toujours ouverte après quelques
/// secondes, ou fermée sans erreur).
pub fn try_launch(path: &str) -> Result<bool> {
    let mut c = std::process::Command::new(path);
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    // TAMGA lui-même en AppImage : ses variables ne doivent pas passer au programme lancé.
    if std::env::var_os("APPIMAGE").is_some() {
        for k in ["LD_LIBRARY_PATH", "LD_PRELOAD", "APPIMAGE", "APPDIR", "OWD", "ARGV0", "GTK_PATH", "GIO_MODULE_DIR", "PYTHONHOME", "PYTHONPATH", "QT_PLUGIN_PATH", "GSETTINGS_SCHEMA_DIR"] {
            c.env_remove(k);
        }
    }
    let mut child = c.spawn()?;
    for _ in 0..50 {
        if let Some(st) = child.try_wait()? {
            return Ok(st.success());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    // Toujours ouverte : elle a démarré (elle reste ouverte pour l'utilisateur).
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn update_info() {
        assert_eq!(parse_update_info("gh-releases-zsync|vercel|hyper|latest|Hyper-*-x86_64.AppImage.zsync\0\0"), Some(UpdateSource::GithubZsync { repo: "vercel/hyper".into(), tag: "latest".into(), pattern: "Hyper-*-x86_64.AppImage.zsync".into() }));
        assert_eq!(parse_update_info("zsync|https://example.org/App-x86_64.AppImage.zsync"), Some(UpdateSource::Zsync { url: "https://example.org/App-x86_64.AppImage.zsync".into() }));
        assert_eq!(parse_update_info("zsync|http://example.org/a.zsync"), None);
        assert_eq!(parse_update_info(""), None);
        assert_eq!(parse_update_info("pling-v1-zsync|123"), None);
    }

    #[test]
    fn helpers() {
        assert!(glob_match("Hyper-*-x86_64.AppImage.zsync", "Hyper-3.4.1-x86_64.AppImage.zsync"));
        assert!(!glob_match("Hyper-*-x86_64.AppImage.zsync", "Hyper-3.4.1-arm64.AppImage.zsync"));
        assert!(glob_match("App-?.AppImage", "App-1.AppImage"));
        assert_eq!(join_url("https://ex.org/dl/a/App.AppImage.zsync", "App.AppImage"), "https://ex.org/dl/a/App.AppImage");
        assert_eq!(join_url("https://ex.org/dl/a/App.zsync", "/b/App.AppImage"), "https://ex.org/b/App.AppImage");
        assert_eq!(join_url("https://ex.org/a.zsync", "https://cdn.ex.org/App.AppImage"), "https://cdn.ex.org/App.AppImage");
        assert!(same_key("BC528686B50D79E339D3721CEB3E94ADBE1229CF", "eb3e94adbe1229cf"));
        assert!(!same_key("BC528686B50D79E339D3721CEB3E94ADBE1229CF", "0000000000000000"));
        assert!(!same_key("", ""));
        let z = parse_zsync_head(b"zsync: 0.6.2\nFilename: App-2.0-x86_64.AppImage\nMTime: x\nBlocksize: 2048\nLength: 1234\nHash-Lengths: 2,2,5\nURL: App-2.0-x86_64.AppImage\nSHA-1: ABCDEF\n\n\x00\x01binaire").unwrap();
        assert_eq!(z, ZsyncHead { filename: "App-2.0-x86_64.AppImage".into(), length: Some(1234), url: "App-2.0-x86_64.AppImage".into(), sha1: "abcdef".into() });
        assert_eq!(name_version_of_file("Hyper-3.4.1.AppImage"), ("Hyper".into(), "3.4.1".into()));
        assert_eq!(name_version_of_file("Obsidian-1.7.7-x86_64.AppImage"), ("Obsidian".into(), "1.7.7".into()));
        assert_eq!(name_version_of_file("appimagetool-x86_64.AppImage"), ("appimagetool".into(), "".into()));
        let assets: Vec<serde_json::Value> = serde_json::from_str(r#"[{"name":"Obsidian-1.8.0.AppImage"},{"name":"Obsidian-1.8.0-arm64.AppImage"},{"name":"obsidian_1.8.0_amd64.deb"}]"#).unwrap();
        assert_eq!(pick_asset(&assets, "Obsidian-1.7.7.AppImage", "x86_64").unwrap()["name"], "Obsidian-1.8.0.AppImage");
        assert_eq!(pick_asset(&assets, "Obsidian-1.7.7-arm64.AppImage", "aarch64").unwrap()["name"], "Obsidian-1.8.0-arm64.AppImage");
        assert_eq!(pick_asset(&assets, "Autre.AppImage", "x86_64").unwrap()["name"], "Obsidian-1.8.0.AppImage");
    }

    #[test]
    fn trash_spec() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("vieux.AppImage");
        std::fs::write(&f, b"x").unwrap();
        // Corbeille dans un dossier d'essai (sans gio) : fichier + .trashinfo.
        let home = d.path().join("data");
        std::env::set_var("XDG_DATA_HOME", &home);
        let had_gio = crate::distro::which("gio").is_some();
        if !had_gio {
            trash(&f).unwrap();
            assert!(home.join("Trash/files/vieux.AppImage").exists());
            assert!(std::fs::read_to_string(home.join("Trash/info/vieux.AppImage.trashinfo")).unwrap().contains("Path=/"));
        }
    }
}
