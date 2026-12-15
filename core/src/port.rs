//! TamgaPort : rendre portable un programme Windows (voir tamga_sfx::port pour ce qu'il y a sur la clé).
//! TamgaPort: make a Windows program portable by capturing its installation.
//!
//! 1. `start` note l'état de Windows : dossiers du premier niveau de Program Files, AppData,
//!    ProgramData…, clés du registre de chaque éditeur, programmes installés, raccourcis.
//! 2. L'utilisateur installe le programme comme d'habitude.
//! 3. `finish` compare : ce qui est apparu est le programme (son dossier, ses données, ses clés),
//!    et `build` le range sur la clé avec le menu TamgaPort.exe.
//!
//! Tout passe par les outils de Windows (reg.exe, PowerShell) : rien de ce code n'écrit dans le
//! registre ; seule la lecture sert ici.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
pub use tamga_sfx::port::{Base, DataDir, PortApp, APP_FILE, NAME, REG_FILE};

/// Clés du registre de l'ordinateur (HKLM) d'un programme portable : posées seulement quand le
/// menu tourne en administrateur.
pub const REG_FILE_MACHINE: &str = "registre-machine.reg";

/// Dossiers connus où l'installation d'un programme crée quelque chose.
const ROOTS: &[(&str, &str, &str)] = &[
    // (identifiant, variable d'environnement, sous-dossier)
    ("PROGRAMFILES", "ProgramFiles", ""),
    ("PROGRAMFILESX86", "ProgramFiles(x86)", ""),
    ("LOCALPROGRAMS", "LOCALAPPDATA", "Programs"),
    ("APPDATA", "APPDATA", ""),
    ("LOCALAPPDATA", "LOCALAPPDATA", ""),
    ("PROGRAMDATA", "ProgramData", ""),
];

/// Où sont les raccourcis (menu Démarrer, Bureaux).
const SHORTCUT_ROOTS: &[(&str, &str)] = &[
    ("APPDATA", "Microsoft\\Windows\\Start Menu\\Programs"),
    ("ProgramData", "Microsoft\\Windows\\Start Menu\\Programs"),
    ("USERPROFILE", "Desktop"),
    ("PUBLIC", "Desktop"),
];

/// Clés où chaque éditeur range les siennes.
const REG_ROOTS: &[&str] = &["HKCU\\Software", "HKLM\\SOFTWARE", "HKLM\\SOFTWARE\\WOW6432Node"];

/// Listes des programmes installés (« Programmes et fonctionnalités »).
const UNINSTALL_ROOTS: &[&str] = &[
    "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    "HKLM\\SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
    "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
];

/// État de Windows à un moment donné.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Snapshot {
    /// Chemin réel de chaque dossier connu.
    pub roots: BTreeMap<String, String>,
    /// Noms du premier niveau de chaque dossier connu.
    pub dirs: BTreeMap<String, BTreeSet<String>>,
    /// Clés du registre : « HKCU\Software\Éditeur » et « HKCU\Software\Éditeur\Produit ».
    pub keys: BTreeSet<String>,
    /// Entrées de « Programmes et fonctionnalités ».
    pub uninstall: BTreeSet<String>,
    /// Raccourcis .lnk (chemins complets).
    pub shortcuts: BTreeSet<String>,
}

/// Ce qui est apparu entre deux états.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Changes {
    /// (identifiant du dossier connu, nom) : (« PROGRAMFILES », « 7-Zip »).
    pub dirs: Vec<(String, String)>,
    pub keys: Vec<String>,
    pub uninstall: Vec<String>,
    pub shortcuts: Vec<String>,
}

pub fn diff(before: &Snapshot, after: &Snapshot) -> Changes {
    let mut c = Changes::default();
    for (root, names) in &after.dirs {
        let old = before.dirs.get(root);
        for n in names {
            if !old.is_some_and(|o| o.contains(n)) && !tamga_sfx::port::is_noise(n) {
                c.dirs.push((root.clone(), n.clone()));
            }
        }
    }
    // Une clé « Éditeur\Produit » nouvelle sous un éditeur nouveau : l'éditeur suffit.
    let new_keys: Vec<&String> = after.keys.difference(&before.keys).collect();
    for k in &new_keys {
        let parent = k.rsplit_once('\\').map(|(p, _)| p.to_string()).unwrap_or_default();
        let under_new = new_keys.iter().any(|o| **o == parent);
        if !under_new && !reg_noise(k) {
            c.keys.push((*k).clone());
        }
    }
    c.uninstall = after.uninstall.difference(&before.uninstall).cloned().collect();
    c.shortcuts = after.shortcuts.difference(&before.shortcuts).cloned().collect();
    c
}

/// Clé de Windows lui-même (« HKCU\Software\Microsoft\… », « …\Classes\… ») : jamais au programme.
fn reg_noise(key: &str) -> bool {
    let lower = key.to_lowercase();
    let root = REG_ROOTS.iter().filter(|r| lower.starts_with(&(r.to_lowercase() + "\\"))).max_by_key(|r| r.len());
    let rest = root.map(|r| &key[r.len() + 1..]).unwrap_or(key);
    rest.split('\\').any(tamga_sfx::port::is_noise)
}

/// Ce que TAMGA a trouvé du programme installé.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Found {
    pub name: String,
    pub version: String,
    pub publisher: String,
    /// Dossier d'installation (« C:\Program Files\7-Zip »).
    pub install_dir: String,
    /// Programmes proposés : le principal d'abord (chemins complets).
    pub exes: Vec<String>,
    pub data: Vec<DataDir>,
    pub registry: Vec<String>,
    /// Autres dossiers créés, qui ne seront pas emportés (pour le dire à l'utilisateur).
    pub left: Vec<String>,
}

/// Informations d'une entrée de « Programmes et fonctionnalités ».
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UninstallInfo {
    pub name: String,
    pub version: String,
    pub publisher: String,
    pub location: String,
    pub icon: String,
}

/// Assemble ce qui a changé en un programme. `info` : les entrées de désinstallation lues ;
/// `targets` : programmes visés par les nouveaux raccourcis ; `exes_in` : programmes d'un dossier.
pub fn found(after: &Snapshot, ch: &Changes, info: &[UninstallInfo], targets: &[String], exes_in: &dyn Fn(&str) -> Vec<String>) -> Found {
    let mut f = Found::default();
    let main_info = info.iter().find(|i| !i.name.is_empty());
    if let Some(i) = main_info {
        f.name = i.name.clone();
        f.version = i.version.clone();
        f.publisher = i.publisher.clone();
    }
    let path_of = |root: &str, n: &str| after.roots.get(root).map(|r| format!("{}\\{n}", r.trim_end_matches('\\')));
    // Dossier du programme : celui de l'entrée de désinstallation, sinon le nouveau dossier de
    // Program Files (ou de %LOCALAPPDATA%\Programs) visé par un raccourci, sinon le premier.
    let program_dirs: Vec<String> = ch.dirs.iter().filter(|(r, _)| r.starts_with("PROGRAMFILES") || r == "LOCALPROGRAMS").filter_map(|(r, n)| path_of(r, n)).collect();
    let lower = |s: &str| s.trim_end_matches('\\').to_lowercase();
    let by_info = main_info.map(|i| i.location.trim_matches('"').to_string()).filter(|l| l.len() > 3);
    let by_shortcut = program_dirs.iter().find(|d| targets.iter().any(|t| lower(t).starts_with(&(lower(d) + "\\")))).cloned();
    f.install_dir = by_info.or(by_shortcut).or_else(|| program_dirs.first().cloned()).unwrap_or_default().trim_end_matches('\\').to_string();
    if f.name.is_empty() {
        f.name = f.install_dir.rsplit('\\').next().unwrap_or("").to_string();
    }
    // Programmes : raccourcis vers le dossier, icône de l'entrée, puis les autres .exe du dossier.
    let inside = |p: &str| !f.install_dir.is_empty() && lower(p).starts_with(&(lower(&f.install_dir) + "\\"));
    let mut exes: Vec<String> = targets.iter().filter(|t| inside(t) && lower(t).ends_with(".exe") && !is_uninstaller(t)).cloned().collect();
    if let Some(i) = main_info {
        let icon = i.icon.trim_matches('"').split(',').next().unwrap_or("").trim().to_string();
        if inside(&icon) && lower(&icon).ends_with(".exe") && !is_uninstaller(&icon) {
            exes.push(icon);
        }
    }
    if !f.install_dir.is_empty() {
        exes.extend(exes_in(&f.install_dir).into_iter().filter(|e| !is_uninstaller(e)));
    }
    let mut seen = BTreeSet::new();
    f.exes = exes.into_iter().filter(|e| seen.insert(lower(e))).collect();
    // Données : nouveaux dossiers de %APPDATA%, %LOCALAPPDATA% et %PROGRAMDATA%.
    for (r, n) in &ch.dirs {
        let base = match r.as_str() {
            "APPDATA" => Some(Base::AppData),
            "LOCALAPPDATA" if n != "Programs" => Some(Base::LocalAppData),
            "PROGRAMDATA" => Some(Base::ProgramData),
            _ => None,
        };
        match base {
            Some(b) => f.data.push(DataDir { base: b, rel: n.clone() }),
            None => {
                if let Some(p) = path_of(r, n).filter(|p| lower(p) != lower(&f.install_dir)) {
                    f.left.push(p);
                }
            }
        }
    }
    f.registry = ch.keys.clone();
    f
}

fn is_uninstaller(p: &str) -> bool {
    let n = p.rsplit('\\').next().unwrap_or(p).to_lowercase();
    n.starts_with("unins") || n.contains("uninstall") || n.starts_with("setup")
}

/* ------------------------------------------------------------------ Windows : lecture de l'état */

fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// Lance une commande sans fenêtre de console et retourne sa sortie.
fn quiet(cmd: &str, args: &[&str]) -> Option<String> {
    let mut c = std::process::Command::new(cmd);
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let out = c.output().ok()?;
    out.status.success().then(|| decode(&out.stdout))
}

/// Sortie de reg.exe ou de PowerShell : UTF-8, ou la page de code de la console.
fn decode(b: &[u8]) -> String {
    match String::from_utf8(b.to_vec()) {
        Ok(s) => s,
        Err(_) => b.iter().map(|&c| c as char).collect(),
    }
}

/// Sous-clés directes d'une clé (« HKCU\Software » → « HKCU\Software\7-Zip »…), d'après reg.exe.
fn subkeys(key: &str) -> Vec<String> {
    let Some(out) = quiet("reg", &["query", key]) else { return vec![] };
    parse_subkeys(&out, key)
}

/// Lignes de « reg query » : les sous-clés sont les lignes qui commencent par HKEY_.
pub fn parse_subkeys(out: &str, key: &str) -> Vec<String> {
    let short = |l: &str| l.replacen("HKEY_CURRENT_USER", "HKCU", 1).replacen("HKEY_LOCAL_MACHINE", "HKLM", 1);
    let me = short(key).to_lowercase();
    out.lines()
        .map(|l| l.trim_end())
        .filter(|l| l.starts_with("HKEY_"))
        .map(short)
        .filter(|k| k.to_lowercase() != me)
        .collect()
}

/// Valeurs texte d'une clé (« DisplayName    REG_SZ    7-Zip 24.08 »).
pub fn parse_values(out: &str) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    for l in out.lines() {
        if !l.starts_with("    ") {
            continue;
        }
        let t = l.trim();
        for kind in ["REG_EXPAND_SZ", "REG_SZ", "REG_DWORD"] {
            let sep = format!("    {kind}    ");
            if let Some((name, value)) = t.split_once(&sep) {
                m.insert(name.trim().to_string(), value.trim().to_string());
                break;
            }
            let end = format!("    {kind}");
            if let Some(name) = t.strip_suffix(&end) {
                m.insert(name.trim().to_string(), String::new());
                break;
            }
        }
    }
    m
}

fn names_in(dir: &Path) -> BTreeSet<String> {
    std::fs::read_dir(dir).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default()
}

fn lnk_in(dir: &Path, out: &mut BTreeSet<String>, depth: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() && depth < 4 {
            lnk_in(&p, out, depth + 1);
        } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
            out.insert(p.to_string_lossy().to_string());
        }
    }
}

/// Note l'état de Windows.
pub fn snapshot() -> Result<Snapshot> {
    if !cfg!(windows) {
        bail!("err.win_only");
    }
    let mut s = Snapshot::default();
    for (id, var, sub) in ROOTS {
        let Some(base) = env(var) else { continue };
        let path = if sub.is_empty() { PathBuf::from(&base) } else { Path::new(&base).join(sub) };
        s.roots.insert(id.to_string(), path.to_string_lossy().to_string());
        s.dirs.insert(id.to_string(), names_in(&path));
    }
    for root in REG_ROOTS {
        for vendor in subkeys(root) {
            let last = vendor.rsplit('\\').next().unwrap_or("").to_string();
            s.keys.insert(vendor.clone());
            if !tamga_sfx::port::is_noise(&last) {
                s.keys.extend(subkeys(&vendor));
            }
        }
    }
    for root in UNINSTALL_ROOTS {
        s.uninstall.extend(subkeys(root));
    }
    for (var, sub) in SHORTCUT_ROOTS {
        if let Some(base) = env(var) {
            lnk_in(&Path::new(&base).join(sub), &mut s.shortcuts, 0);
        }
    }
    Ok(s)
}

fn uninstall_info(key: &str) -> UninstallInfo {
    let v = quiet("reg", &["query", key]).map(|o| parse_values(&o)).unwrap_or_default();
    let get = |k: &str| v.get(k).cloned().unwrap_or_default();
    UninstallInfo { name: get("DisplayName"), version: get("DisplayVersion"), publisher: get("Publisher"), location: get("InstallLocation"), icon: get("DisplayIcon") }
}

/// Programmes visés par des raccourcis .lnk (PowerShell et WScript.Shell).
fn shortcut_targets(lnks: &[String]) -> Vec<String> {
    if lnks.is_empty() {
        return vec![];
    }
    let list: Vec<String> = lnks.iter().map(|l| format!("'{}'", l.replace('\'', "''"))).collect();
    let script = format!("$s = New-Object -ComObject WScript.Shell; foreach ($l in @({})) {{ $s.CreateShortcut($l).TargetPath }}", list.join(","));
    quiet("powershell.exe", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .map(|o| o.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect())
        .unwrap_or_default()
}

/// Programmes (.exe) d'un dossier, les plus proches de la racine d'abord.
pub fn exes_in(dir: &str) -> Vec<String> {
    let mut out: Vec<(usize, String)> = Vec::new();
    fn walk(d: &Path, depth: usize, out: &mut Vec<(usize, String)>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && depth < 3 {
                walk(&p, depth + 1, out);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("exe")) {
                out.push((depth, p.to_string_lossy().to_string()));
            }
        }
    }
    walk(Path::new(dir), 0, &mut out);
    out.sort();
    out.into_iter().map(|(_, p)| p).collect()
}

/// Fichier où l'état d'avant l'installation est gardé entre `start` et `finish`.
pub fn state_file() -> PathBuf {
    let base = env("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("TAMGA").join("port").join("avant.json")
}

/// Étape 1 : note l'état de Windows avant l'installation.
pub fn start() -> Result<()> {
    let s = snapshot()?;
    let f = state_file();
    std::fs::create_dir_all(f.parent().unwrap())?;
    std::fs::write(&f, serde_json::to_vec(&s)?)?;
    Ok(())
}

/// Étape 3 : ce qui est apparu depuis `start`.
pub fn finish() -> Result<Found> {
    let before: Snapshot = serde_json::from_slice(&std::fs::read(state_file()).context("err.port_not_started")?)?;
    let after = snapshot()?;
    let ch = diff(&before, &after);
    let info: Vec<UninstallInfo> = ch.uninstall.iter().map(|k| uninstall_info(k)).collect();
    let targets = shortcut_targets(&ch.shortcuts);
    let f = found(&after, &ch, &info, &targets, &exes_in);
    if f.install_dir.is_empty() {
        bail!("err.port_nothing");
    }
    Ok(f)
}

/* ------------------------------------------------------------------ fabrication sur la clé */

/// Choix de l'utilisateur pour fabriquer le programme portable.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Choices {
    pub name: String,
    /// Programme principal (chemin complet, dans le dossier d'installation).
    pub exe: String,
    /// Racine de la clé (« E:\ ») ou d'un dossier qui en tient lieu.
    pub out: String,
}

fn copy_dir(from: &Path, to: &Path) -> Result<u64> {
    let mut n = 0;
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let p = e.path();
        let dst = to.join(e.file_name());
        let ft = e.file_type()?;
        if ft.is_dir() {
            n += copy_dir(&p, &dst)?;
        } else if ft.is_file() {
            n += std::fs::copy(&p, &dst).with_context(|| format!("{} → {}", p.display(), dst.display()))?;
        }
    }
    Ok(n)
}

/// Texte d'un fichier .reg (UTF-16 avec BOM, comme « reg export » l'écrit, ou UTF-8).
pub fn read_reg(b: &[u8]) -> String {
    if b.len() >= 2 && b[0] == 0xFF && b[1] == 0xFE {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else {
        String::from_utf8_lossy(b).trim_start_matches('\u{feff}').to_string()
    }
}

/// Écrit un fichier .reg comme reg.exe les lit (UTF-16 avec BOM).
pub fn reg_bytes(text: &str) -> Vec<u8> {
    let mut v = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        v.extend_from_slice(&u.to_le_bytes());
    }
    v
}

/// Réunit plusieurs « reg export » en un seul fichier (un seul en-tête).
pub fn merge_reg(parts: &[String]) -> String {
    let mut out = String::from("Windows Registry Editor Version 5.00\r\n");
    for p in parts {
        let body = p.trim_start_matches('\u{feff}');
        let body = body.strip_prefix("Windows Registry Editor Version 5.00").unwrap_or(body);
        out.push_str("\r\n");
        out.push_str(body.trim_matches(['\r', '\n']));
        out.push_str("\r\n");
    }
    out
}

/// Exporte des clés avec reg.exe ; les clés absentes sont ignorées.
fn export_keys(keys: &[String], tmp: &Path) -> Vec<String> {
    let mut parts = Vec::new();
    for (i, k) in keys.iter().enumerate() {
        let f = tmp.join(format!("k{i}.reg"));
        if quiet("reg", &["export", k, &f.to_string_lossy(), "/y"]).is_some() {
            if let Ok(b) = std::fs::read(&f) {
                parts.push(read_reg(&b));
            }
        }
    }
    parts
}

/// Range le programme sur la clé : `<out>\TamgaPort\<nom>\` (App, Data, tamgaport.json) et le menu
/// `<out>\TamgaPort.exe`. Retourne le dossier du programme.
pub fn build(f: &Found, c: &Choices, progress: &dyn Fn(&str, &str)) -> Result<PathBuf> {
    if !cfg!(windows) {
        bail!("err.win_only");
    }
    let root = PathBuf::from(&c.out);
    if !root.is_dir() {
        bail!("err.port_out_missing");
    }
    let name = if c.name.trim().is_empty() { f.name.clone() } else { c.name.trim().to_string() };
    let dir = root.join(NAME).join(tamga_sfx::port::folder_name(&name));
    if dir.join(APP_FILE).exists() {
        bail!("err.port_exists: {}", dir.display());
    }
    let install = Path::new(&f.install_dir);
    let exe_rel = Path::new(&c.exe).strip_prefix(install).map(|p| p.to_string_lossy().to_string()).context("err.port_exe_outside")?;
    progress("port.copy_app", &f.install_dir);
    copy_dir(install, &dir.join("App"))?;
    for d in &f.data {
        let Some(base) = env(d.base.env()) else { continue };
        let src = Path::new(&base).join(&d.rel);
        if src.is_dir() {
            progress("port.copy_data", &src.to_string_lossy());
            copy_dir(&src, &dir.join("Data").join(d.base.env()).join(&d.rel))?;
        }
    }
    // Registre : celui de l'utilisateur et celui de l'ordinateur, chacun dans son fichier, le
    // dossier d'installation remplacé par une marque.
    let tmp = tempfile::tempdir()?;
    let (user, machine): (Vec<String>, Vec<String>) = f.registry.iter().cloned().partition(|k| k.starts_with("HKCU"));
    std::fs::create_dir_all(dir.join("Data"))?;
    for (keys, file) in [(user, REG_FILE), (machine, REG_FILE_MACHINE)] {
        let parts = export_keys(&keys, tmp.path());
        if !parts.is_empty() {
            let text = tamga_sfx::port::mark_app_dir(&merge_reg(&parts), &f.install_dir);
            std::fs::write(dir.join("Data").join(file), reg_bytes(&text))?;
        }
    }
    let others: Vec<String> = f.exes.iter().filter(|e| **e != c.exe).filter_map(|e| Path::new(e).strip_prefix(install).ok().map(|p| p.to_string_lossy().to_string())).take(12).collect();
    let app = PortApp {
        format: 1,
        name: name.clone(),
        version: f.version.clone(),
        publisher: f.publisher.clone(),
        exe: exe_rel,
        args: vec![],
        others,
        install_dir: f.install_dir.clone(),
        data: f.data.clone(),
        registry: f.registry.clone(),
        tokens: tamga_sfx::port::tokens_of(&[&name, &f.publisher, &c.exe, &f.install_dir]),
    };
    std::fs::write(dir.join(APP_FILE), serde_json::to_vec_pretty(&app)?)?;
    progress("port.menu", &root.join(tamga_sfx::port::exe_name()).to_string_lossy());
    write_menu(&root)?;
    Ok(dir)
}

/// Le menu TamgaPort.exe à la racine de la clé (remplacé s'il vient d'une autre version de TAMGA).
pub fn write_menu(root: &Path) -> Result<()> {
    let man = tamga_sfx::Manifest {
        format: tamga_sfx::FORMAT,
        kind: Some(tamga_sfx::Kind::Port),
        id: NAME.to_lowercase(),
        name: NAME.into(),
        version: crate::TAMGA_VERSION.into(),
        publisher: "TAMGA".into(),
        launch: tamga_sfx::Launch::default(),
        desktop_shortcut: false,
        start_menu: false,
        ..Default::default()
    };
    let out = root.join(tamga_sfx::port::exe_name());
    crate::winpack::build(&man, vec![], None, &out, &|_| {})?;
    Ok(())
}

/// Programmes portables d'une clé.
pub fn list(root: &Path) -> Vec<(PathBuf, PortApp)> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(root.join(NAME)) else { return out };
    for e in rd.flatten() {
        let f = e.path().join(APP_FILE);
        if let Some(a) = std::fs::read(&f).ok().and_then(|b| serde_json::from_slice::<PortApp>(&b).ok()) {
            out.push((e.path(), a));
        }
    }
    out.sort_by(|a, b| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(dirs: &[(&str, &[&str])], keys: &[&str], uninstall: &[&str], lnk: &[&str]) -> Snapshot {
        let mut s = Snapshot::default();
        for (r, ns) in dirs {
            let path = match *r {
                "PROGRAMFILES" => "C:\\Program Files",
                "APPDATA" => "C:\\Users\\a\\AppData\\Roaming",
                "LOCALAPPDATA" => "C:\\Users\\a\\AppData\\Local",
                _ => "C:\\ProgramData",
            };
            s.roots.insert(r.to_string(), path.into());
            s.dirs.insert(r.to_string(), ns.iter().map(|n| n.to_string()).collect());
        }
        s.keys = keys.iter().map(|k| k.to_string()).collect();
        s.uninstall = uninstall.iter().map(|k| k.to_string()).collect();
        s.shortcuts = lnk.iter().map(|k| k.to_string()).collect();
        s
    }

    /// Installation de 7-Zip : son dossier, ses clés, son entrée, son raccourci ; Windows a aussi
    /// créé des choses à lui pendant ce temps (ignorées).
    #[test]
    fn capture_7zip() {
        let before = snap(
            &[("PROGRAMFILES", &["Common Files", "Internet Explorer"]), ("APPDATA", &["Microsoft"]), ("LOCALAPPDATA", &["Microsoft", "Temp"]), ("PROGRAMDATA", &["Microsoft"])],
            &["HKCU\\Software\\Microsoft", "HKLM\\SOFTWARE\\Microsoft", "HKCU\\Software\\Microsoft\\Office"],
            &["HKLM\\...\\Uninstall\\Edge"],
            &[],
        );
        let after = snap(
            &[
                ("PROGRAMFILES", &["Common Files", "Internet Explorer", "7-Zip"]),
                ("APPDATA", &["Microsoft", "7-Zip"]),
                ("LOCALAPPDATA", &["Microsoft", "Temp", "D3DSCache", "Programs"]),
                ("PROGRAMDATA", &["Microsoft"]),
            ],
            &["HKCU\\Software\\Microsoft", "HKLM\\SOFTWARE\\Microsoft", "HKCU\\Software\\Microsoft\\Office", "HKCU\\Software\\Microsoft\\Windows Search", "HKLM\\SOFTWARE\\7-Zip", "HKLM\\SOFTWARE\\7-Zip\\Options", "HKCU\\Software\\7-Zip"],
            &["HKLM\\...\\Uninstall\\Edge", "HKLM\\...\\Uninstall\\7-Zip"],
            &["C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs\\7-Zip\\7-Zip File Manager.lnk"],
        );
        let ch = diff(&before, &after);
        // D3DSCache (Windows) et Programs (dossier des installations par utilisateur) : pas au programme.
        assert_eq!(ch.dirs, vec![("APPDATA".to_string(), "7-Zip".to_string()), ("PROGRAMFILES".into(), "7-Zip".into())]);
        // « Microsoft\Windows Search » : la clé d'un éditeur de Windows, pas celle du programme.
        assert_eq!(ch.keys, vec!["HKCU\\Software\\7-Zip".to_string(), "HKLM\\SOFTWARE\\7-Zip".to_string()]);
        let info = vec![UninstallInfo { name: "7-Zip 24.08 (x64)".into(), version: "24.08".into(), publisher: "Igor Pavlov".into(), location: "C:\\Program Files\\7-Zip\\".into(), icon: "C:\\Program Files\\7-Zip\\7zFM.exe".into() }];
        let targets = vec!["C:\\Program Files\\7-Zip\\7zFM.exe".to_string()];
        let exes = |_: &str| vec!["C:\\Program Files\\7-Zip\\7z.exe".to_string(), "C:\\Program Files\\7-Zip\\Uninstall.exe".into(), "C:\\Program Files\\7-Zip\\7zFM.exe".into()];
        let f = found(&after, &ch, &info, &targets, &exes);
        assert_eq!(f.name, "7-Zip 24.08 (x64)");
        assert_eq!(f.install_dir, "C:\\Program Files\\7-Zip");
        assert_eq!(f.exes, vec!["C:\\Program Files\\7-Zip\\7zFM.exe".to_string(), "C:\\Program Files\\7-Zip\\7z.exe".into()]);
        assert_eq!(f.data, vec![DataDir { base: Base::AppData, rel: "7-Zip".into() }]);
        assert_eq!(f.registry.len(), 2);
    }

    /// Programme installé pour l'utilisateur seul, sans entrée de désinstallation.
    #[test]
    fn capture_without_uninstall_entry() {
        let before = snap(&[("PROGRAMFILES", &[]), ("APPDATA", &[])], &[], &[], &[]);
        let after = snap(&[("PROGRAMFILES", &["Compteur TAMGA"]), ("APPDATA", &[])], &["HKCU\\Software\\TamgaTest"], &[], &[]);
        let ch = diff(&before, &after);
        let f = found(&after, &ch, &[], &[], &|d| vec![format!("{d}\\compteur.exe")]);
        assert_eq!(f.name, "Compteur TAMGA");
        assert_eq!(f.exes, vec!["C:\\Program Files\\Compteur TAMGA\\compteur.exe".to_string()]);
        assert_eq!(f.registry, vec!["HKCU\\Software\\TamgaTest".to_string()]);
    }

    #[test]
    fn reg_tools() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\r\n    (Default)    REG_SZ    \r\n\r\nHKEY_CURRENT_USER\\Software\\7-Zip\r\nHKEY_CURRENT_USER\\Software\\Microsoft\r\n";
        assert_eq!(parse_subkeys(out, "HKCU\\Software"), vec!["HKCU\\Software\\7-Zip".to_string(), "HKCU\\Software\\Microsoft".into()]);
        let v = parse_values("\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\X\r\n    DisplayName    REG_SZ    7-Zip 24.08 (x64)\r\n    InstallLocation    REG_SZ    C:\\Program Files\\7-Zip\\\r\n    NoModify    REG_DWORD    0x1\r\n    Empty    REG_SZ\r\n");
        assert_eq!(v["DisplayName"], "7-Zip 24.08 (x64)");
        assert_eq!(v["InstallLocation"], "C:\\Program Files\\7-Zip\\");
        assert_eq!(v["Empty"], "");
        let a = "Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Software\\A]\r\n\"x\"=\"1\"\r\n\r\n";
        let b = "\u{feff}Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Software\\B]\r\n\"y\"=dword:00000002\r\n";
        let m = merge_reg(&[a.into(), b.into()]);
        assert_eq!(m.matches("Windows Registry Editor").count(), 1);
        assert!(m.contains("[HKEY_CURRENT_USER\\Software\\A]") && m.contains("\"y\"=dword:00000002"));
        assert_eq!(read_reg(&reg_bytes(&m)), m);
    }
}
