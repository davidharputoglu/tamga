//! AppImage rangées sur cet ordinateur : les dossiers où on les met (celui d'AppImageLauncher,
//! ~/Applications, Téléchargements, Bureau…) et les AppImage qui s'y trouvent.
//! AppImages kept on this computer: the folders people put them in (AppImageLauncher's,
//! ~/Applications, Downloads, Desktop…) and the AppImages found there.

use serde::Serialize;
use std::path::{Path, PathBuf};

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home().join(".config"))
}

/// « ~/x », « $HOME/x » → chemin complet.
fn expand(s: &str, home: &Path) -> PathBuf {
    let s = s.trim().trim_matches('"');
    if s == "~" {
        return home.to_path_buf();
    }
    if let Some(r) = s.strip_prefix("~/") {
        return home.join(r);
    }
    if let Some(r) = s.strip_prefix("$HOME") {
        return PathBuf::from(format!("{}{r}", home.display()));
    }
    PathBuf::from(s)
}

/// Dossier de l'utilisateur lu dans user-dirs.dirs (« XDG_DOWNLOAD_DIR », « XDG_DESKTOP_DIR »).
pub fn user_dir(key: &str) -> Option<PathBuf> {
    let h = home();
    let text = std::fs::read_to_string(config_dir().join("user-dirs.dirs")).ok()?;
    let prefix = format!("{key}=");
    text.lines().filter_map(|l| l.trim().strip_prefix(&prefix)).map(|v| expand(v, &h)).find(|p| p.is_absolute() && p.is_dir())
}

/// Réglages d'AppImageLauncher (~/.config/appimagelauncher.cfg).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LauncherConfig {
    /// Dossier où il range les AppImage « intégrées » (~/Applications si rien n'est dit).
    pub destination: Option<PathBuf>,
    /// Dossiers surveillés en plus (« additional_directories_to_watch », séparés par « : »).
    pub watched: Vec<PathBuf>,
}

/// Lit le fichier de réglages d'AppImageLauncher (format INI de Qt).
pub fn parse_launcher_config(text: &str, home: &Path) -> LauncherConfig {
    let mut c = LauncherConfig::default();
    let mut section = String::new();
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with(';') {
            continue;
        }
        if l.starts_with('[') && l.ends_with(']') {
            section = l[1..l.len() - 1].trim().to_ascii_lowercase();
            continue;
        }
        let Some((k, v)) = l.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim().trim_matches('"'));
        match (section.as_str(), k) {
            ("appimagelauncher", "destination") if !v.is_empty() => {
                let p = expand(v, home);
                if p.is_absolute() {
                    c.destination = Some(p);
                }
            }
            ("appimagelauncherd", "additional_directories_to_watch") => {
                // Comme AppImageLauncher : les morceaux vides et les chemins relatifs sont ignorés.
                c.watched = v.split(':').filter(|d| !d.trim().is_empty()).map(|d| expand(d, home)).filter(|p| p.is_absolute()).collect();
            }
            _ => {}
        }
    }
    c
}

/// Réglages d'AppImageLauncher, s'il est installé et configuré.
pub fn launcher_config() -> Option<LauncherConfig> {
    let text = std::fs::read_to_string(config_dir().join("appimagelauncher.cfg")).ok()?;
    Some(parse_launcher_config(&text, &home()))
}

/// Un dossier où chercher des AppImage, et pourquoi.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Folder {
    pub path: PathBuf,
    /// « appimagelauncher », « applications », « downloads », « desktop », « bin », « added ».
    pub why: &'static str,
    /// Profondeur fouillée : 2 pour les dossiers d'applications (« ~/Applications/FreeCAD/… »).
    #[serde(skip)]
    pub depth: usize,
}

/// Dossiers où l'on range des AppImage, qui existent sur cet ordinateur (sans doublon).
/// `added` : dossiers ajoutés par l'utilisateur dans TAMGA.
pub fn folders(added: &[PathBuf]) -> Vec<Folder> {
    let h = home();
    let mut v: Vec<Folder> = Vec::new();
    let mut push = |p: PathBuf, why: &'static str, depth: usize| {
        if !p.is_dir() {
            return;
        }
        let key = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
        if v.iter().any(|f| std::fs::canonicalize(&f.path).unwrap_or_else(|_| f.path.clone()) == key) {
            return;
        }
        v.push(Folder { path: p, why, depth });
    };
    if let Some(c) = launcher_config() {
        if let Some(d) = c.destination {
            push(d, "appimagelauncher", 2);
        }
        for d in c.watched {
            push(d, "appimagelauncher", 2);
        }
    }
    for d in added {
        push(d.clone(), "added", 2);
    }
    // ~/Applications : AppImageLauncher (par défaut), AM/AppMan ; ~/AppImages : Gear Lever.
    for d in ["Applications", "AppImages", "Apps", "apps", ".local/share/AppImage"] {
        push(h.join(d), "applications", 2);
    }
    push(PathBuf::from("/Applications"), "applications", 2);
    push(user_dir("XDG_DOWNLOAD_DIR").unwrap_or_else(|| h.join("Downloads")), "downloads", 1);
    for d in ["Downloads", "Téléchargements"] {
        push(h.join(d), "downloads", 1);
    }
    push(user_dir("XDG_DESKTOP_DIR").unwrap_or_else(|| h.join("Desktop")), "desktop", 1);
    for d in [".local/bin", "bin"] {
        push(h.join(d), "bin", 1);
    }
    push(PathBuf::from("/opt"), "applications", 2);
    v
}

/// Le nom de fichier est-il celui d'une AppImage ?
pub fn is_appimage_name(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".appimage")
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let Ok(ft) = e.file_type() else { continue };
        // Les dossiers liés ne sont pas suivis (pas de boucle) ; les fichiers liés, si.
        if ft.is_dir() {
            if depth > 1 {
                walk(&p, depth - 1, out);
            }
        } else if is_appimage_name(&name) && p.is_file() {
            out.push(p);
        }
    }
}

/// Toutes les AppImage des dossiers habituels (et de ceux ajoutés), sans doublon.
pub fn list(added: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for f in folders(added) {
        walk(&f.path, f.depth, &mut out);
    }
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|p| seen.insert(std::fs::canonicalize(p).unwrap_or_else(|_| p.clone())));
    out
}

/// Le nom (en minuscules) commence-t-il par `prefix`, suivi d'un séparateur ?
/// « Hyper-3.4.1.AppImage », « hyper_x86_64.appimage », « Hyper.AppImage » : oui pour « hyper » ;
/// « Hyperion.AppImage » : non.
pub fn name_matches(file_name: &str, prefix: &str) -> bool {
    let low = file_name.to_ascii_lowercase();
    if !is_appimage_name(&low) {
        return false;
    }
    match low.strip_prefix(&prefix.to_ascii_lowercase()) {
        Some(rest) => rest.chars().next().is_some_and(|c| !c.is_ascii_alphanumeric()),
        None => false,
    }
}

/// L'AppImage la plus récente dont le nom commence par `prefix` (« hyper » → Hyper-3.4.1.AppImage).
pub fn find_named(prefix: &str) -> Option<PathBuf> {
    // Liste gardée quelques secondes : la liste des terminaux cherche plusieurs noms à la suite.
    static CACHE: std::sync::Mutex<Option<(std::time::Instant, Vec<PathBuf>)>> = std::sync::Mutex::new(None);
    let all = {
        let mut g = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        match g.as_ref() {
            Some((t, v)) if t.elapsed() < std::time::Duration::from_secs(5) => v.clone(),
            _ => {
                let v = list(&[]);
                *g = Some((std::time::Instant::now(), v.clone()));
                v
            }
        }
    };
    all.into_iter()
        .filter(|p| p.file_name().is_some_and(|n| name_matches(&n.to_string_lossy(), prefix)))
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
}

/// Rend une AppImage exécutable si elle ne l'est pas (téléchargée telle quelle).
pub fn make_executable(p: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let m = std::fs::metadata(p)?.permissions().mode();
        if m & 0o100 == 0 {
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(m | 0o100 | ((m & 0o044) >> 2)))?;
        }
    }
    let _ = p;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appimagelauncher_config() {
        let home = Path::new("/home/ali");
        let text = "[AppImageLauncher]\n# ask_to_move = true\ndestination = ~/Logiciels\nenable_daemon = true\n\n\n\
                    [appimagelauncherd]\nadditional_directories_to_watch = ~/Autres:/media/d/Apps::relatif\n";
        let c = parse_launcher_config(text, home);
        assert_eq!(c.destination, Some(PathBuf::from("/home/ali/Logiciels")));
        assert_eq!(c.watched, vec![PathBuf::from("/home/ali/Autres"), PathBuf::from("/media/d/Apps")]);
        // Fichier créé par AppImageLauncher sans réglage : tout est en commentaire.
        let c = parse_launcher_config("[AppImageLauncher]\n# destination = ~/Applications\n[appimagelauncherd]\n# additional_directories_to_watch = ~/x:/y\n", home);
        assert_eq!(c, LauncherConfig::default());
    }

    #[test]
    fn names() {
        assert!(name_matches("Hyper-3.4.1.AppImage", "hyper"));
        assert!(name_matches("hyper_3.4.1_x86_64.appimage", "hyper"));
        assert!(name_matches("Hyper.AppImage", "hyper"));
        assert!(!name_matches("Hyperion-1.0.AppImage", "hyper"));
        assert!(!name_matches("Hyper-3.4.1.deb", "hyper"));
        assert!(name_matches("WezTerm-20240203-110809-5046fc22-Ubuntu20.04.AppImage", "wezterm"));
    }

    #[test]
    fn finds_appimages_in_folders() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("FreeCAD")).unwrap();
        std::fs::write(d.path().join("Hyper-3.4.1.AppImage"), b"x").unwrap();
        std::fs::write(d.path().join("FreeCAD/FreeCAD_1.0.AppImage"), b"x").unwrap();
        std::fs::write(d.path().join("notes.txt"), b"x").unwrap();
        let mut out = Vec::new();
        walk(d.path(), 2, &mut out);
        out.sort();
        assert_eq!(out.len(), 2);
        let mut flat = Vec::new();
        walk(d.path(), 1, &mut flat);
        assert_eq!(flat, vec![d.path().join("Hyper-3.4.1.AppImage")]);
        let f = d.path().join("Hyper-3.4.1.AppImage");
        make_executable(&f).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_ne!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o100, 0);
        }
    }
}
