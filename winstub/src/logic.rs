//! Partie commune (indépendante de Windows) : options de la ligne de commande, choix de
//! l'installation, extraction des fichiers et journal de ce qui a été installé.
//! Platform-independent logic: command-line options, choices, extraction, install record.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tamga_sfx::{Footer, Manifest, Slice};

/// Options de la ligne de commande (installation sans fenêtre, comme NSIS / Inno Setup) :
/// /S  /D=C:\Dossier  /LANG=fr  /ALLUSERS  /CURRENTUSER  /DESKTOP=0|1  /STARTMENU=0|1
/// /ASSOC=0|1  /COMPONENTS=a,b
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opts {
    pub silent: bool,
    pub dir: Option<PathBuf>,
    pub lang: Option<String>,
    pub all_users: Option<bool>,
    pub desktop: Option<bool>,
    pub start_menu: Option<bool>,
    pub assoc: Option<bool>,
    pub components: Option<Vec<String>>,
    /// Relancé avec les droits d'administrateur par l'assistant (pas de questions).
    pub elevated: bool,
    /// Désinstallation : dossier du programme (la copie temporaire du désinstallateur tourne).
    pub uninstall_from: Option<PathBuf>,
    /// Désinstallation déjà confirmée par l'utilisateur.
    pub confirmed: bool,
    /// Arguments qui ne sont pas des options (transmis au programme portable).
    pub rest: Vec<String>,
}

fn flag(v: &str) -> bool {
    !matches!(v.trim(), "0" | "no" | "non" | "false")
}

pub fn parse_opts(args: &[String]) -> Opts {
    let mut o = Opts::default();
    let mut it = args.iter().enumerate();
    while let Some((i, a)) = it.next() {
        let up = a.to_ascii_uppercase();
        let val = a.split_once('=').map(|(_, v)| v.to_string()).unwrap_or_default();
        if up == "/S" || up == "/SILENT" || up == "/VERYSILENT" || up == "/Q" {
            o.silent = true;
        } else if up.starts_with("/D=") || up.starts_with("/DIR=") {
            // Comme NSIS : /D= vient en dernier et prend tout le reste (chemin avec espaces,
            // même quand le programme appelant n'a pas mis de guillemets).
            let mut v = val.clone();
            for rest in &args[i + 1..] {
                v.push(' ');
                v.push_str(rest);
            }
            o.dir = Some(PathBuf::from(v.trim().trim_matches('"')));
            break;
        } else if up.starts_with("/LANG=") {
            o.lang = Some(val.to_ascii_lowercase());
        } else if up == "/ALLUSERS" {
            o.all_users = Some(true);
        } else if up == "/CURRENTUSER" {
            o.all_users = Some(false);
        } else if up.starts_with("/DESKTOP") {
            o.desktop = Some(val.is_empty() || flag(&val));
        } else if up == "/NODESKTOP" {
            o.desktop = Some(false);
        } else if up.starts_with("/STARTMENU") {
            o.start_menu = Some(val.is_empty() || flag(&val));
        } else if up == "/NOSTARTMENU" {
            o.start_menu = Some(false);
        } else if up.starts_with("/ASSOC") {
            o.assoc = Some(val.is_empty() || flag(&val));
        } else if up == "/NOASSOC" {
            o.assoc = Some(false);
        } else if up.starts_with("/COMPONENTS=") {
            o.components = Some(val.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect());
        } else if up == "/ELEVATED" {
            o.elevated = true;
        } else if up == "/CONFIRMED" {
            o.confirmed = true;
        } else if up.starts_with("/UNINSTALL_FROM=") {
            o.uninstall_from = Some(PathBuf::from(val.trim_matches('"')));
        } else {
            o.rest.push(a.clone());
        }
    }
    o
}

/// Choix de l'installation.
#[derive(Clone, Debug, PartialEq)]
pub struct Choices {
    pub lang: String,
    pub dir: PathBuf,
    pub all_users: bool,
    pub desktop: bool,
    pub start_menu: bool,
    pub assoc: bool,
    pub components: Vec<String>,
}

impl Choices {
    /// Options de la ligne de commande qui reproduisent ces choix (relance en administrateur).
    pub fn to_args(&self) -> Vec<String> {
        let mut v = vec![
            format!("/LANG={}", self.lang),
            if self.all_users { "/ALLUSERS".into() } else { "/CURRENTUSER".into() },
            format!("/DESKTOP={}", self.desktop as u8),
            format!("/STARTMENU={}", self.start_menu as u8),
            format!("/ASSOC={}", self.assoc as u8),
            format!("/COMPONENTS={}", self.components.join(",")),
        ];
        // /D= en dernier, comme le veut l'usage (le chemin peut contenir des espaces).
        v.push(format!("/D={}", self.dir.display()));
        v
    }
}

/// Nom de dossier sans les caractères interdits par Windows.
pub fn folder_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect();
    let s = s.trim().trim_end_matches('.').trim().to_string();
    if s.is_empty() {
        "Programme".into()
    } else {
        s
    }
}

/// Choix par défaut, puis ceux donnés en ligne de commande.
pub fn choices(man: &Manifest, lang: &str, opts: &Opts, user_programs: &Path, program_files: &Path) -> Choices {
    let all_users = opts.all_users.unwrap_or(false);
    let base = if all_users { program_files } else { user_programs };
    Choices {
        lang: lang.to_string(),
        dir: opts.dir.clone().unwrap_or_else(|| base.join(folder_name(&man.name))),
        all_users,
        desktop: opts.desktop.unwrap_or(man.desktop_shortcut),
        start_menu: opts.start_menu.unwrap_or(man.start_menu),
        assoc: opts.assoc.unwrap_or(!man.associations.is_empty()),
        components: opts.components.clone().unwrap_or_else(|| man.components.iter().filter(|c| c.required || c.default).map(|c| c.id.clone()).collect()),
    }
}

/// Le fichier de l'archive fait-il partie des éléments choisis ?
pub fn selected(man: &Manifest, chosen: &[String], name: &str) -> bool {
    let mut owner = None;
    for c in &man.components {
        if c.prefixes.iter().any(|p| name.starts_with(p.as_str())) {
            owner = Some(c);
            break;
        }
    }
    match owner {
        Some(c) => c.required || chosen.iter().any(|x| *x == c.id),
        None => true,
    }
}

/// « {app} » → dossier du programme.
pub fn subst(s: &str, app: &Path) -> String {
    s.replace("{app}", &app.to_string_lossy())
}

/// Ligne de commande Windows : arguments entre guillemets si besoin.
pub fn quote(a: &str) -> String {
    if !a.is_empty() && !a.contains([' ', '\t', '"']) {
        return a.to_string();
    }
    let mut out = String::from("\"");
    let mut bs = 0;
    for c in a.chars() {
        match c {
            '\\' => bs += 1,
            '"' => {
                out.push_str(&"\\".repeat(bs * 2 + 1));
                out.push('"');
                bs = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(bs));
                out.push(c);
                bs = 0;
            }
        }
    }
    out.push_str(&"\\".repeat(bs * 2));
    out.push('"');
    out
}

pub fn fmt_size(b: u64) -> String {
    let b = b as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} GB", b / 1024.0 / 1024.0 / 1024.0)
    } else if b >= 1024.0 * 1024.0 {
        format!("{:.1} MB", b / 1024.0 / 1024.0)
    } else {
        format!("{:.0} KB", (b / 1024.0).max(1.0))
    }
}

/// Ce qui a été installé (enregistré dans le dossier du programme, pour la désinstallation).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    pub name: String,
    pub version: String,
    pub lang: String,
    pub all_users: bool,
    pub dir: PathBuf,
    /// Fichiers installés (relatifs au dossier).
    pub files: Vec<String>,
    /// Raccourcis créés (chemins complets).
    #[serde(default)]
    pub shortcuts: Vec<PathBuf>,
    /// Clés de registre créées (« HKCU\Software\… »).
    #[serde(default)]
    pub registry: Vec<String>,
    /// Extensions associées au programme (« .bjt »), et la valeur précédente éventuelle.
    #[serde(default)]
    pub assoc: Vec<(String, String)>,
}

pub const RECORD_FILE: &str = "uninstall.json";
pub const UNINSTALLER: &str = "uninstall.exe";

/// Ouvre l'archive placée dans le .exe.
pub fn open_payload(exe: &Path, f: &Footer) -> std::io::Result<zip::ZipArchive<Slice<File>>> {
    let file = File::open(exe)?;
    let slice = Slice::new(file, f.payload_offset, f.payload_len)?;
    zip::ZipArchive::new(slice).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))
}

/// Extrait les fichiers choisis dans `dir`. `progress(fait, total, fichier)`.
pub fn extract(exe: &Path, f: &Footer, man: &Manifest, chosen: &[String], dir: &Path, progress: &mut dyn FnMut(u64, u64, &str)) -> std::io::Result<Vec<String>> {
    let mut za = open_payload(exe, f)?;
    let mut total = 0u64;
    for i in 0..za.len() {
        let e = za.by_index_raw(i).map_err(zerr)?;
        if !e.is_dir() && selected(man, chosen, e.name()) {
            total += e.size();
        }
    }
    std::fs::create_dir_all(dir)?;
    let mut done = 0u64;
    let mut files = Vec::new();
    let mut buf = vec![0u8; 256 * 1024];
    for i in 0..za.len() {
        let mut e = za.by_index(i).map_err(zerr)?;
        let Some(rel) = e.enclosed_name() else { continue };
        let name = e.name().to_string();
        let out = dir.join(&rel);
        if e.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if !selected(man, chosen, &name) {
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p)?;
        }
        progress(done, total, &name);
        // Un fichier en cours d'utilisation (mise à jour) : on le renomme pour pouvoir écrire.
        if out.exists() && std::fs::remove_file(&out).is_err() {
            let _ = std::fs::rename(&out, out.with_extension("old-tamga"));
        }
        let mut w = File::create(&out)?;
        loop {
            let n = e.read(&mut buf)?;
            if n == 0 {
                break;
            }
            w.write_all(&buf[..n])?;
            done += n as u64;
        }
        files.push(rel.to_string_lossy().replace('/', "\\"));
    }
    progress(total, total, "");
    Ok(files)
}

fn zerr(e: zip::result::ZipError) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string())
}

/// Le désinstallateur : le lanceur seul (sans l'archive), avec une description « uninstall ».
pub fn write_uninstaller(exe: &Path, f: &Footer, man: &Manifest, out: &Path) -> std::io::Result<()> {
    let mut src = File::open(exe)?;
    let mut stub = vec![0u8; f.payload_offset as usize];
    src.read_exact(&mut stub)?;
    let mut m = man.clone();
    m.kind = Some(tamga_sfx::Kind::Uninstall);
    let mj = serde_json::to_vec(&m).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
    let footer = Footer { payload_offset: stub.len() as u64, payload_len: 0, manifest_offset: stub.len() as u64, manifest_len: mj.len() as u64, format: tamga_sfx::FORMAT };
    let tmp = out.with_extension("exe.new");
    {
        let mut w = File::create(&tmp)?;
        w.write_all(&stub)?;
        w.write_all(&mj)?;
        w.write_all(&footer.to_bytes())?;
    }
    if out.exists() && std::fs::remove_file(out).is_err() {
        let _ = std::fs::rename(out, out.with_extension("old-tamga"));
    }
    std::fs::rename(&tmp, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tamga_sfx::{Component, Launch};

    fn man() -> Manifest {
        Manifest {
            format: 1,
            name: "Bonjour: TAMGA?".into(),
            id: "bonjour".into(),
            version: "1.0".into(),
            launch: Launch { exe: "jre\\bin\\javaw.exe".into(), args: vec!["-jar".into(), "{app}\\app.jar".into()], ..Default::default() },
            components: vec![Component { id: "doc".into(), prefixes: vec!["doc/".into()], default: false, ..Default::default() }, Component { id: "main".into(), prefixes: vec!["app.jar".into()], required: true, ..Default::default() }],
            desktop_shortcut: true,
            start_menu: true,
            ..Default::default()
        }
    }

    #[test]
    fn options_and_choices() {
        let a: Vec<String> = ["/S", "/LANG=FR", "/NODESKTOP", "/COMPONENTS=doc", "--x", "/D=C:\\Mes", "Programmes\\B"].iter().map(|s| s.to_string()).collect();
        let o = parse_opts(&a);
        assert!(o.silent);
        assert_eq!(o.lang.as_deref(), Some("fr"));
        assert_eq!(o.desktop, Some(false));
        assert_eq!(o.dir, Some(PathBuf::from("C:\\Mes Programmes\\B")));
        assert_eq!(o.rest, vec!["--x"]);
        let m = man();
        let c = choices(&m, "fr", &Opts::default(), Path::new("/u"), Path::new("/pf"));
        assert_eq!(c.dir, PathBuf::from("/u/Bonjour  TAMGA"));
        assert_eq!(c.components, vec!["main"]);
        assert!(selected(&m, &c.components, "app.jar") && !selected(&m, &c.components, "doc/a.txt") && selected(&m, &c.components, "jre/bin/java.exe"));
        let c2 = choices(&m, "fr", &o, Path::new("/u"), Path::new("/pf"));
        assert!(!c2.desktop && c2.components == vec!["doc"]);
        assert_eq!(parse_opts(&c2.to_args()).dir, c2.dir.clone().into());
        assert_eq!(quote("C:\\a b\\x.jar"), "\"C:\\a b\\x.jar\"");
        assert_eq!(quote("simple"), "simple");
        assert_eq!(quote("a\"b"), "\"a\\\"b\"");
        assert_eq!(subst("{app}\\app.jar", Path::new("C:\\P")), "C:\\P\\app.jar");
        assert_eq!(fmt_size(5 * 1024 * 1024), "5.0 MB");
    }
}
