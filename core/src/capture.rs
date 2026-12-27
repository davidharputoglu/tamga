//! Paquets faits à partir de ce qui n'en a pas :
//!  1. le dossier d'un programme (rangé tout entier dans un dossier : /opt/jeu, ~/Logiciels/x…) ;
//!  2. une installation « capturée » (comme checkinstall) : code source (make install…) ou
//!     script .sh lancé dans une copie du système mise à l'écart. Tout ce que l'installation
//!     écrit va dans un dossier temporaire (système de fichiers superposé, overlayfs) : rien
//!     n'est installé pour de vrai. TAMGA garde les fichiers NOUVEAUX et en fait un paquet.
//!
//! Packages made from things that have none: a program folder, or a captured installation.

use crate::distro::which;
use crate::elf;
use crate::model::{Format, Metadata, Package};
use crate::tree::{Entry, Tree};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/* ------------------------------------------------------------------ noms et versions */

/// Nom de paquet propre : minuscules, chiffres, « + . - ».
pub fn package_name(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() || "+.-".contains(c) {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches(|c| c == '-' || c == '.').to_string();
    if out.is_empty() { "programme".into() } else { out }
}

/// « hello-2.12.1 » → (« hello », « 2.12.1 ») ; « Jeu_v1.3 » → (« Jeu », « 1.3 »).
pub fn split_name_version(base: &str) -> (String, Option<String>) {
    let b = base.trim();
    for (i, c) in b.char_indices() {
        if (c == '-' || c == '_' || c == ' ') && i > 0 {
            let rest = &b[i + 1..];
            let rest = rest.strip_prefix('v').or_else(|| rest.strip_prefix('V')).unwrap_or(rest);
            if rest.chars().next().map(|x| x.is_ascii_digit()).unwrap_or(false)
                && rest.chars().all(|x| x.is_ascii_alphanumeric() || "._+~-".contains(x))
            {
                // « 1.4-installer », « 2.0_linux_x64 » : la version s'arrête avant le premier mot.
                let bytes: Vec<char> = rest.chars().collect();
                let mut end = bytes.len();
                for k in 0..bytes.len().saturating_sub(1) {
                    if "-_".contains(bytes[k]) && bytes[k + 1].is_ascii_alphabetic() {
                        end = k;
                        break;
                    }
                }
                let v: String = bytes[..end].iter().collect();
                return (b[..i].to_string(), Some(v));
            }
        }
    }
    (b.to_string(), None)
}

/* ------------------------------------------------------------------ 1. dossier d'un programme */

/// Ce que TAMGA comprend d'un dossier de programme.
#[derive(Clone, Debug, Serialize)]
pub struct FolderInfo {
    pub path: String,
    pub name: String,
    pub title: String,
    pub version: String,
    /// Programmes qu'on peut lancer (chemins relatifs au dossier), le plus probable d'abord.
    pub candidates: Vec<String>,
    /// Icône trouvée (chemin relatif).
    pub icon: Option<String>,
    /// Programme avec fenêtres (sinon : en ligne de commande, lancé dans un terminal).
    pub gui: bool,
    /// Où le paquet le remettra : même endroit, ou /opt/<nom> pour un dossier personnel.
    pub dest: String,
    pub file_count: usize,
    pub size: u64,
}

/// Choix de l'utilisateur pour le paquet.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct FolderChoice {
    pub name: Option<String>,
    pub title: Option<String>,
    pub version: Option<String>,
    pub main: Option<String>,
    pub dest: Option<String>,
    /// Entrée dans le menu des applications (avec l'icône).
    #[serde(default = "yes")]
    pub menu: bool,
}

fn yes() -> bool {
    true
}

fn walk_files(dir: &Path, rel: &str, depth: usize, out: &mut Vec<(String, std::fs::Metadata)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
        let Ok(md) = std::fs::symlink_metadata(e.path()) else { continue };
        let is_dir = md.is_dir();
        out.push((r.clone(), md));
        if is_dir && depth < 64 {
            walk_files(&e.path(), &r, depth + 1, out);
        }
    }
}

fn head(path: &Path, n: usize) -> Vec<u8> {
    let mut b = Vec::new();
    if let Ok(f) = std::fs::File::open(path) {
        let _ = f.take(n as u64).read_to_end(&mut b);
    }
    b
}

const GUI_LIBS: &[&str] = &["libX11", "libgtk", "libgdk", "libQt", "libSDL", "libGL", "libEGL", "libwayland", "libvulkan", "libglfw", "libxcb"];

/// Regarde un dossier de programme : nom, version, programmes à lancer, icône.
pub fn inspect_folder(dir: &Path) -> Result<FolderInfo> {
    if !dir.is_dir() {
        bail!("err.folder_not_dir");
    }
    let dir = std::fs::canonicalize(dir)?;
    let base = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "programme".into());
    let (title, ver) = split_name_version(&base);
    let name = package_name(&title);
    let mut files = Vec::new();
    walk_files(&dir, "", 0, &mut files);
    if files.iter().filter(|(_, m)| !m.is_dir()).count() == 0 {
        bail!("err.folder_empty");
    }
    // Programmes : exécutables (ELF ou script « #! »), pas trop profonds, sans les bibliothèques.
    let lname = name.to_lowercase();
    let mut cands: Vec<(i32, String)> = Vec::new();
    for (r, md) in &files {
        if !md.is_file() || crate::osfs::file_mtime_mode(&dir.join(r), md).1 & 0o111 == 0 || r.matches('/').count() > 2 {
            continue;
        }
        let file = r.rsplit('/').next().unwrap_or(r).to_lowercase();
        if file.contains(".so") || file.starts_with("uninstall") || file.ends_with(".desktop") {
            continue;
        }
        let h = head(&dir.join(r), 4);
        let elf_file = h.starts_with(b"\x7fELF");
        if !elf_file && !h.starts_with(b"#!") {
            continue;
        }
        let stem = file.split('.').next().unwrap_or(&file).to_string();
        let mut score = 0;
        if stem == lname || stem.replace(['-', '_'], "") == lname.replace(['-', '_'], "") {
            score += 100;
        } else if stem.contains(&lname) || lname.contains(&stem) {
            score += 60;
        }
        if file == "apprun" {
            score += 50;
        }
        if ["start", "run", "launch", "launcher"].iter().any(|k| stem.starts_with(k)) {
            score += 30;
        }
        if elf_file {
            score += 10;
        }
        score -= 10 * r.matches('/').count() as i32;
        cands.push((score, r.clone()));
    }
    cands.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let candidates: Vec<String> = cands.into_iter().map(|(_, r)| r).collect();
    // Icône : svg d'abord, sinon la plus grande image dont le nom fait penser à une icône.
    let mut icon: Option<(i64, String)> = None;
    for (r, md) in &files {
        if !md.is_file() || r.matches('/').count() > 3 {
            continue;
        }
        let l = r.to_lowercase();
        let file = l.rsplit('/').next().unwrap_or(&l).to_string();
        let ext_ok = [".png", ".svg", ".xpm", ".ico"].iter().any(|e| file.ends_with(e));
        let iconish = file.starts_with("icon") || file.starts_with("logo") || file.starts_with(&lname) || l.contains("icons/") || file == ".diricon";
        if !(ext_ok || file == ".diricon") || !iconish {
            continue;
        }
        let score = if file.ends_with(".svg") { 1_000_000_000 } else { md.len() as i64 };
        if icon.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
            icon = Some((score, r.clone()));
        }
    }
    let main = candidates.first().cloned();
    let gui = match &main {
        Some(m) => {
            let p = dir.join(m);
            if head(&p, 4).starts_with(b"\x7fELF") {
                let mut t = Tree::new()?;
                let mut f = std::fs::File::open(&p)?;
                let b = t.store.add_reader(&mut f)?;
                t.insert("x", Entry::file(b, 0o755, 0));
                let e = elf::scan(&t);
                e.needed.keys().any(|n| GUI_LIBS.iter().any(|g| n.starts_with(g)))
            } else {
                true
            }
        }
        None => false,
    };
    let s = dir.to_string_lossy().into_owned();
    // Déjà à une place de programme (/opt/jeu, /usr/local/jeu…) : il y retourne. Sinon (dossier
    // personnel, clé USB, dossier de Windows…) : /opt/<nom>.
    let in_place = s.starts_with('/') && ["/opt/", "/usr/local/", "/usr/games/", "/usr/lib/", "/usr/share/", "/srv/"].iter().any(|p| s.starts_with(p) && s.len() > p.len());
    let dest = if in_place { s.clone() } else { format!("/opt/{name}") };
    Ok(FolderInfo {
        path: s,
        name,
        title,
        version: ver.unwrap_or_else(|| "1.0".into()),
        candidates,
        icon: icon.map(|(_, r)| r),
        gui,
        dest,
        file_count: files.iter().filter(|(_, m)| !m.is_dir()).count(),
        size: files.iter().filter(|(_, m)| m.is_file()).map(|(_, m)| m.len()).sum(),
    })
}

fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Fait le paquet d'un dossier de programme : le dossier à sa place (ou dans /opt), une commande
/// pour le lancer dans /usr/bin, et son entrée dans le menu avec son icône.
pub fn package_folder(dir: &Path, choice: &FolderChoice) -> Result<Package> {
    let info = inspect_folder(dir)?;
    let dir = PathBuf::from(&info.path);
    let name = package_name(choice.name.as_deref().filter(|s| !s.trim().is_empty()).unwrap_or(&info.name));
    let title = choice.title.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| info.title.clone());
    let version = choice.version.clone().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| info.version.clone());
    let dest = choice.dest.clone().filter(|s| s.starts_with('/')).unwrap_or_else(|| info.dest.clone());
    let dest = dest.trim_end_matches('/').to_string();
    if dest.is_empty() || ["/usr", "/etc", "/bin", "/lib", "/var", "/opt"].contains(&dest.as_str()) {
        bail!("err.folder_dest");
    }
    let main = choice.main.clone().or_else(|| info.candidates.first().cloned());
    let mut tree = Tree::new()?;
    let mut files = Vec::new();
    walk_files(&dir, "", 0, &mut files);
    let mut unreadable = 0;
    for (r, md) in &files {
        let target = format!("{dest}/{r}");
        let (mtime, mode) = crate::osfs::file_mtime_mode(&dir.join(r), md);
        if md.file_type().is_symlink() {
            if let Ok(t) = std::fs::read_link(dir.join(r)) {
                tree.insert(&target, Entry::symlink(&t.to_string_lossy(), mtime));
            }
        } else if md.is_dir() {
            tree.insert(&target, Entry::dir(mode | 0o755, mtime));
        } else if md.is_file() {
            match std::fs::File::open(dir.join(r)).map_err(anyhow::Error::from).and_then(|mut f| tree.store.add_reader(&mut f)) {
                // Lisible par tous une fois installé (le dossier venait peut-être d'un compte personnel).
                Ok(b) => tree.insert(&target, Entry::file(b, mode | 0o444, mtime)),
                Err(_) => unreadable += 1,
            }
        }
    }
    tree.insert(&dest, Entry::dir(0o755, 0));
    let mut warnings = vec!["warn.folder_packaged".to_string()];
    if unreadable > 0 {
        warnings.push(format!("warn.installed_unreadable: {unreadable}"));
    }
    // Commande dans /usr/bin et entrée de menu.
    if let Some(m) = &main {
        let exe = format!("{dest}/{m}");
        if let Some(e) = tree.entries.get_mut(exe.trim_start_matches('/')) {
            e.mode |= 0o755;
        }
        let launcher = format!("#!/bin/sh\n# Créé par TAMGA / created by TAMGA\nexec {} \"$@\"\n", sh_quote(&exe));
        tree.add_file_bytes(&format!("usr/bin/{name}"), launcher.as_bytes(), 0o755, 0)?;
        if choice.menu {
            let mut icon_name = String::new();
            if let Some(i) = &info.icon {
                let src = dir.join(i);
                let data = std::fs::read(&src).unwrap_or_default();
                let low = i.to_lowercase();
                if low.ends_with(".svg") || low.ends_with(".xpm") || low.ends_with(".png") {
                    let ext = low.rsplit('.').next().unwrap_or("png");
                    tree.add_file_bytes(&format!("usr/share/pixmaps/{name}.{ext}"), &data, 0o644, 0)?;
                    icon_name = name.clone();
                } else if let Ok(img) = crate::icons::load(&data) {
                    tree.add_file_bytes(&format!("usr/share/pixmaps/{name}.png"), &crate::icons::png(&img, 256)?, 0o644, 0)?;
                    icon_name = name.clone();
                }
            }
            if icon_name.is_empty() {
                let img = crate::icons::generated(&title);
                tree.add_file_bytes(&format!("usr/share/pixmaps/{name}.png"), &crate::icons::png(&img, 256)?, 0o644, 0)?;
                icon_name = name.clone();
            }
            let desktop = format!(
                "[Desktop Entry]\nType=Application\nName={}\nExec=/usr/bin/{name}\nIcon={icon_name}\nPath={dest}\nTerminal={}\nCategories=Utility;\nComment={}\n",
                title.replace('\n', " "),
                if info.gui { "false" } else { "true" },
                title.replace('\n', " ")
            );
            tree.add_file_bytes(&format!("usr/share/applications/{name}.desktop"), desktop.as_bytes(), 0o644, 0)?;
        }
    } else {
        warnings.push("warn.folder_no_program".into());
    }
    let e = elf::scan(&tree);
    let meta = Metadata {
        name,
        version,
        release: "1".into(),
        arch: e.machine.clone().unwrap_or_else(|| "noarch".into()),
        summary: title,
        section: "misc".into(),
        ..Default::default()
    };
    Ok(Package { meta, tree, format: Format::Tar, warnings })
}

/* ------------------------------------------------------------------ 2. installation capturée */

/// Ce que TAMGA devine d'un code source ou d'un script .sh.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaptureGuess {
    pub path: String,
    /// Dossier où lancer les commandes.
    pub workdir: String,
    /// « autotools », « cmake », « meson », « make », « python », « script ».
    pub kind: String,
    pub name: String,
    pub version: String,
    /// Préparation (compilation), lancée en tant qu'utilisateur. Peut être vide.
    pub build: String,
    /// Installation, lancée dans la copie mise à l'écart (en administrateur).
    pub install: String,
    /// Java (Gradle, Maven) : le .jar fabriqué, à ouvrir ensuite comme un .jar (motif).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<String>,
    /// Outils nécessaires qui manquent sur cet ordinateur.
    pub missing: Vec<String>,
    /// Commandes trouvées dans INSTALL, README…
    pub hints: Vec<crate::recipe::Hint>,
    /// Paquets du système que la documentation demande d'installer avant (lignes apt, dnf, pacman…).
    pub system_hints: Vec<crate::recipe::Hint>,
    /// Fichiers du projet lus.
    pub files: Vec<String>,
    /// Outils et bibliothèques qu'il faut pour fabriquer le programme et qui manquent ici.
    pub needs: Vec<crate::builddeps::Wanted>,
    /// Python : modules demandés (requirements.txt, pyproject.toml), dépendances du paquet.
    pub python_requires: Vec<String>,
}

/// Devine les commandes pour un dossier de code source ou un script .sh.
pub fn guess(path: &Path) -> Result<CaptureGuess> {
    let path = std::fs::canonicalize(path).with_context(|| path.display().to_string())?;
    let base = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if path.is_file() {
        let stem = base.trim_end_matches(".sh").trim_end_matches(".run").trim_end_matches(".bin");
        let (n, v) = split_name_version(stem);
        let wd = path.parent().unwrap_or(Path::new("/")).to_string_lossy().into_owned();
        return Ok(CaptureGuess {
            path: path.to_string_lossy().into_owned(),
            workdir: wd,
            kind: "script".into(),
            name: package_name(&n),
            version: v.unwrap_or_else(|| "1.0".into()),
            build: String::new(),
            install: format!("sh {}", sh_quote(&path.to_string_lossy())),
            artifact: None,
            missing: Vec::new(),
            hints: Vec::new(),
            system_hints: Vec::new(),
            files: Vec::new(),
            needs: Vec::new(),
            python_requires: Vec::new(),
        });
    }
    if !path.is_dir() {
        bail!("err.capture_source");
    }
    // Le projet dit lui-même comment le fabriquer (CMakeLists.txt, package.json, Cargo.toml…), sinon sa
    // documentation (INSTALL, README…).
    let (n, v) = split_name_version(&base);
    let r = crate::recipe::detect(&path);
    // Outils et bibliothèques nécessaires qui manquent sur cet ordinateur.
    let needs = crate::sysrepo::Manager::detect(&crate::distro::SystemInfo::detect())
        .map(|m| crate::builddeps::missing(&crate::builddeps::from_project(&path, &r, m), m))
        .unwrap_or_default();
    Ok(CaptureGuess {
        path: path.to_string_lossy().into_owned(),
        workdir: path.to_string_lossy().into_owned(),
        kind: r.kind,
        name: package_name(r.name.as_deref().unwrap_or(&n)),
        version: r.version.or(v).unwrap_or_else(|| "1.0".into()),
        build: r.build,
        install: r.install,
        artifact: r.artifact,
        missing: r.missing,
        hints: r.hints,
        system_hints: r.system_hints,
        files: r.files,
        needs,
        python_requires: r.python_requires,
    })
}

/// Lance une commande (shell) dans un dossier, ligne par ligne vers `on_line`. Retourne le code.
pub fn run_logged(argv: &[String], cwd: &Path, on_line: &(dyn Fn(String) + Send + Sync)) -> Result<i32> {
    crate::vlog!("capture", "$ {}", argv.join(" "));
    // Session administrateur ouverte : pas de nouveau mot de passe.
    if let Some(r) = crate::rootsession::run_elevated(argv, Some(cwd), &mut |l| on_line(l)) {
        return r;
    }
    let mut child = Command::new(&argv[0])
        .args(&argv[1..])
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| argv[0].clone())?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let mut threads = Vec::new();
    for out in [child.stdout.take().map(|o| Box::new(o) as Box<dyn Read + Send>), child.stderr.take().map(|o| Box::new(o) as Box<dyn Read + Send>)].into_iter().flatten() {
        let tx = tx.clone();
        threads.push(std::thread::spawn(move || {
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = tx.send(l);
            }
        }));
    }
    drop(tx);
    for l in rx {
        crate::vlog!("capture", "{l}");
        on_line(l);
    }
    for t in threads {
        let _ = t.join();
    }
    Ok(child.wait()?.code().unwrap_or(-1))
}

/// « c99 » et « c89 » (les compilateurs C de POSIX) manquent sur certains systèmes (openSUSE), alors
/// que make les appelle pour les Makefile marqués « .POSIX: » (nsxiv…). Le temps de la fabrication, ils
/// sont remplacés par le compilateur C du système.
fn with_posix_cc(cmd: &str) -> String {
    let missing: Vec<&str> = ["c99", "c89"].into_iter().filter(|c| which(c).is_none()).collect();
    let Some(cc) = ["cc", "gcc", "clang"].into_iter().find(|c| which(c).is_some()) else {
        return cmd.to_string();
    };
    if missing.is_empty() {
        return cmd.to_string();
    }
    let dir = std::env::temp_dir().join(format!("tamga-c99-{}", std::process::id()));
    if std::fs::create_dir_all(&dir).is_err() {
        return cmd.to_string();
    }
    for c in &missing {
        let f = dir.join(c);
        let std = if *c == "c89" { "c89" } else { "c99" };
        if std::fs::write(&f, format!("#!/bin/sh\n# TAMGA : {c} absent de ce système.\nexec {cc} -std={std} \"$@\"\n")).is_err() {
            return cmd.to_string();
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755));
        }
    }
    format!("PATH=\"$PATH:{}\"; export PATH\n{cmd}", dir.display())
}

/// Préparation (compilation) en tant qu'utilisateur.
pub fn build(workdir: &Path, cmd: &str, on_line: &(dyn Fn(String) + Send + Sync)) -> Result<()> {
    if cmd.trim().is_empty() {
        return Ok(());
    }
    let code = run_logged(&["sh".into(), "-c".into(), with_posix_cc(cmd)], workdir, on_line)?;
    if code != 0 {
        bail!("err.capture_build: {code}");
    }
    Ok(())
}

/// Fabrique ; quand la fabrication échoue parce qu'il manque un outil ou une bibliothèque (« No package
/// 'gtk+-3.0' found », « fatal error: SDL.h »…), l'installe et recommence (trois fois au plus). Sans
/// `install_missing`, l'erreur dit ce qui manque (« err.capture_build_needs: gtk+-3.0, SDL2/SDL.h »).
pub fn build_with_deps(workdir: &Path, cmd: &str, install_missing: bool, elevation: crate::install::Elevation, on_line: &(dyn Fn(String) + Send + Sync)) -> Result<()> {
    use crate::builddeps::{self, Need};
    if cmd.trim().is_empty() {
        return Ok(());
    }
    let manager = crate::sysrepo::Manager::detect(&crate::distro::SystemInfo::detect());
    let mut tried: Vec<Need> = Vec::new();
    for round in 0..4 {
        let log = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let l2 = log.clone();
        let tee = move |l: String| {
            if let Ok(mut g) = l2.lock() {
                if g.len() < 4 * 1024 * 1024 {
                    g.push_str(&l);
                    g.push('\n');
                }
            }
            on_line(l);
        };
        let code = run_logged(&["sh".into(), "-c".into(), with_posix_cc(cmd)], workdir, &tee)?;
        if code == 0 {
            return Ok(());
        }
        let text = log.lock().map(|g| g.clone()).unwrap_or_default();
        let Some(m) = manager else { bail!("err.capture_build: {code}") };
        let needs: Vec<Need> = builddeps::from_log(&text).into_iter().map(|w| w.need).filter(|n| !tried.contains(n) && !builddeps::satisfied(n, m)).collect();
        // Rien de reconnaissable à installer (ou déjà essayé) : l'erreur de la fabrication.
        if needs.is_empty() || round == 3 {
            bail!("err.capture_build: {code}");
        }
        if !install_missing {
            bail!("err.capture_build_needs: {}", needs.iter().map(|n| n.label()).collect::<Vec<_>>().join(", "));
        }
        on_line(format!("TAMGA: {}", needs.iter().map(|n| n.label()).collect::<Vec<_>>().join(", ")));
        // Configuration ratée gardée par CMake ou Meson : recommencée de zéro.
        for (marker, dir) in [("build/CMakeCache.txt", None), ("build/meson-private", Some("build"))] {
            if workdir.join(marker).exists() {
                match dir {
                    Some(d) => {
                        let _ = std::fs::remove_dir_all(workdir.join(d));
                    }
                    None => {
                        let _ = std::fs::remove_file(workdir.join(marker));
                    }
                }
            }
        }
        // Lignes de l'installation, affichées une fois celle-ci finie.
        let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let l3 = lines.clone();
        builddeps::install(&needs, m, elevation, move |l| {
            if let Ok(mut g) = l3.lock() {
                g.push(l);
            }
        })?;
        for l in lines.lock().map(|g| g.clone()).unwrap_or_default() {
            on_line(l);
        }
        tried.extend(needs);
    }
    bail!("err.capture_build: 1")
}

/// Python : modules demandés par le projet → paquets de ce système, à déclarer comme dépendances du
/// paquet (pip les a laissés de côté : `--no-deps`). dnf et zypper connaissent « python3dist(nom) ».
pub fn python_depends(reqs: &[String], sys: &crate::distro::SystemInfo) -> Vec<crate::model::Dependency> {
    use crate::model::Family;
    let norm = |s: &str| s.to_lowercase().replace(['_', '.'], "-");
    reqs.iter()
        .filter_map(|r| {
            let n = norm(r);
            let name = match sys.family? {
                Family::Fedora | Family::Suse => format!("python3dist({n})"),
                Family::Debian => match n.as_str() {
                    "pyyaml" => "python3-yaml".into(),
                    "pillow" => "python3-pil".into(),
                    "beautifulsoup4" => "python3-bs4".into(),
                    "scikit-learn" => "python3-sklearn".into(),
                    "opencv-python" | "opencv-python-headless" => "python3-opencv".into(),
                    "pygobject" => "python3-gi".into(),
                    "dbus-python" => "python3-dbus".into(),
                    "python-dateutil" => "python3-dateutil".into(),
                    "pyqt5" => "python3-pyqt5".into(),
                    "pyqt6" => "python3-pyqt6".into(),
                    _ => format!("python3-{}", n.trim_start_matches("python-")),
                },
                Family::Arch => match n.as_str() {
                    "pyyaml" => "python-yaml".into(),
                    "pygobject" => "python-gobject".into(),
                    "dbus-python" => "python-dbus".into(),
                    "pyqt5" => "python-pyqt5".into(),
                    "pyqt6" => "python-pyqt6".into(),
                    "opencv-python" | "opencv-python-headless" => "python-opencv".into(),
                    _ => format!("python-{}", n.trim_start_matches("python-")),
                },
                Family::Generic => return None,
            };
            Some(crate::model::Dependency::simple(&name))
        })
        .collect()
}

/// Java (Gradle, Maven) : le .jar fabriqué, d'après un motif (« build/libs/*.jar »). Les .jar de sources,
/// de documentation ou « plain » sont laissés ; parmi les autres, le plus gros (il contient souvent les
/// bibliothèques du programme).
pub fn find_artifact(workdir: &Path, pattern: &str) -> Result<PathBuf> {
    let (dir, ext) = pattern.rsplit_once("/*").context("err.capture_no_jar")?;
    let mut best: Option<(u64, PathBuf)> = None;
    for e in std::fs::read_dir(workdir.join(dir)).context("err.capture_no_jar")?.flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        if !n.ends_with(ext) || ["-sources", "-javadoc", "-plain", "-tests"].iter().any(|x| n.contains(x)) || n.starts_with("original-") {
            continue;
        }
        let size = e.metadata().map(|m| m.len()).unwrap_or(0);
        if best.as_ref().is_none_or(|(s, _)| size > *s) {
            best = Some((size, e.path()));
        }
    }
    best.map(|(_, p)| p).context("err.capture_no_jar")
}

/// Script lancé en administrateur : copie superposée du système (overlayfs) dans un espace de
/// montage privé, puis la commande d'installation dans cette copie (chroot). Les écritures vont
/// dans STAGE/upper*, le vrai système n'est pas touché.
const HELPER: &str = r#"#!/bin/sh
# Capture d'une installation par TAMGA / installation capture by TAMGA
STAGE="$1"; SRC="$2"; CMD="$3"
OWNER="${PKEXEC_UID:-${SUDO_UID:-}}"
MPS="/"
for mp in /usr /opt /var /etc /srv /usr/local /boot; do
  if mountpoint -q "$mp" 2>/dev/null; then MPS="$MPS $mp"; fi
done
mkdir -p "$STAGE/root"
unshare --mount --propagation private -- sh -s "$STAGE" "$SRC" "$CMD" "$MPS" <<'INNER'
STAGE="$1"; SRC="$2"; CMD="$3"; MPS="$4"
R="$STAGE/root"
for mp in $MPS; do
  key=$(printf '%s' "$mp" | tr '/' '_')
  mkdir -p "$STAGE/upper$key" "$STAGE/work$key"
  mount -t overlay overlay -o "lowerdir=$mp,upperdir=$STAGE/upper$key,workdir=$STAGE/work$key" "$R$mp" || { echo "TAMGA: overlay $mp" >&2; exit 90; }
done
mount --rbind /dev "$R/dev" && mount --make-rslave "$R/dev"
mount -t proc proc "$R/proc"
mount --rbind /sys "$R/sys" && mount --make-rslave "$R/sys"
mount -t tmpfs tmpfs "$R/tmp"
mount -t tmpfs tmpfs "$R/run"
if [ -d /run/systemd/resolve ]; then mkdir -p "$R/run/systemd/resolve" && mount --bind /run/systemd/resolve "$R/run/systemd/resolve"; fi
mkdir -p "$R$SRC" && mount --bind "$SRC" "$R$SRC"
export HOME=/root DEBIAN_FRONTEND=noninteractive
chroot "$R" /bin/sh -c 'cd "$1" && eval "$2"' sh "$SRC" "$CMD"
INNER
CODE=$?
cd "$STAGE" || exit 91
for u in upper*; do
  [ -d "$u" ] || continue
  (cd "$u" && find . -mindepth 1 -printf "%P\t%y\t%m\t%u\t%g\t%l\n") | sed "s#^#$u\t#"
done > "$STAGE/manifest"
if [ -n "$OWNER" ]; then chown -R "$OWNER" "$STAGE" 2>/dev/null; fi
chmod -R u+rwX "$STAGE" 2>/dev/null
exit $CODE
"#;

/// Lance l'installation dans la copie mise à l'écart. Retourne le dossier de travail (à garder
/// jusqu'à `collect`, puis à supprimer).
pub fn run_capture(workdir: &Path, cmd: &str, elevation: crate::install::Elevation, on_line: &(dyn Fn(String) + Send + Sync)) -> Result<PathBuf> {
    if cmd.trim().is_empty() {
        bail!("err.capture_no_command");
    }
    for t in ["unshare", "chroot", "mount", "find"] {
        if which(t).is_none() {
            bail!("err.capture_tools: {t}");
        }
    }
    // Sur le disque (pas en mémoire) : /var/tmp, sinon le cache de l'utilisateur.
    let base = ["/var/tmp"].iter().map(PathBuf::from).find(|p| p.is_dir()).unwrap_or_else(std::env::temp_dir);
    let stage = tempfile::Builder::new().prefix("tamga-capture-").tempdir_in(&base)?.keep();
    let helper = stage.join("capture.sh");
    std::fs::write(&helper, HELPER)?;
    let workdir = std::fs::canonicalize(workdir)?;
    let mut argv: Vec<String> = vec!["sh".into(), helper.to_string_lossy().into(), stage.to_string_lossy().into(), workdir.to_string_lossy().into(), cmd.to_string()];
    if !crate::install::is_root() {
        match elevation {
            crate::install::Elevation::Pkexec => {
                if which("pkexec").is_none() {
                    bail!("err.no_pkexec");
                }
                argv.insert(0, "pkexec".into());
            }
            crate::install::Elevation::Sudo => argv.insert(0, "sudo".into()),
        }
    }
    let code = run_logged(&argv, &workdir, on_line)?;
    if argv[0] == "pkexec" && (code == 126 || code == 127) {
        let _ = std::fs::remove_dir_all(&stage);
        bail!("err.install_cancelled");
    }
    if code == 90 {
        let _ = std::fs::remove_dir_all(&stage);
        bail!("err.capture_overlay");
    }
    if code != 0 {
        on_line(format!("TAMGA: code {code}"));
        let _ = std::fs::remove_dir_all(&stage);
        bail!("err.capture_failed: {code}");
    }
    Ok(stage)
}

/// Chemins jamais repris : système de fichiers virtuels, caches, journaux, bases des
/// gestionnaires de paquets, dossiers personnels…
const NEVER: &[&str] = &[
    "tmp", "var/tmp", "run", "proc", "sys", "dev", "root", "home", "mnt", "media", "lost+found",
    "var/cache", "var/log", "var/lib/dpkg", "var/lib/apt", "var/lib/rpm", "usr/lib/sysimage/rpm", "var/lib/pacman",
    "var/lib/dnf", "var/lib/systemd", "var/lib/PackageKit", "var/backups", "var/mail", "var/spool", "var/lib/tamga",
    "etc/ld.so.cache", "etc/mtab", "etc/resolv.conf", "etc/passwd", "etc/group", "etc/shadow", "etc/gshadow",
    "etc/passwd-", "etc/group-", "etc/shadow-", "etc/gshadow-", "etc/subuid", "etc/subgid",
];

fn never(p: &str) -> bool {
    NEVER.iter().any(|n| p == *n || p.starts_with(&format!("{n}/")))
}

/// Dossier d'écriture → point de montage : « upper_ » → « / », « upper_usr_local » → « /usr/local ».
fn layer_root(layer: &str) -> Option<&'static str> {
    ["/", "/usr", "/opt", "/var", "/etc", "/srv", "/usr/local", "/boot"].into_iter().find(|mp| format!("upper{}", mp.replace('/', "_")) == layer)
}

/// Ce que l'installation a laissé : seulement les fichiers NOUVEAUX deviennent le paquet.
pub fn collect(stage: &Path, workdir: &Path, name: &str, version: &str) -> Result<Package> {
    let manifest = std::fs::read_to_string(stage.join("manifest")).context("err.capture_failed")?;
    let src = std::fs::canonicalize(workdir).unwrap_or_else(|_| workdir.to_path_buf());
    let src_rel = src.to_string_lossy().trim_start_matches('/').to_string();
    let mut tree = Tree::new()?;
    let (mut modified, mut deleted) = (Vec::new(), 0usize);
    let mut seen = BTreeSet::new();
    // Fichiers du paquet de même nom déjà installé (une version précédente : mise à jour d'un code
    // source suivi, ou réinstallation) : ils sont repris, pas laissés de côté comme « déjà présents ».
    let own = owned_files(&package_name(name));
    for line in manifest.lines() {
        let f: Vec<&str> = line.splitn(7, '\t').collect();
        if f.len() < 6 {
            continue;
        }
        let Some(root) = layer_root(f[0]) else { continue };
        let rel = f[1];
        let abs = if root == "/" { format!("/{rel}") } else { format!("{root}/{rel}") };
        let p = abs.trim_start_matches('/').to_string();
        if p.is_empty() || never(&p) || p == src_rel || p.starts_with(&format!("{src_rel}/")) || src_rel.starts_with(&format!("{p}/")) {
            continue;
        }
        let kind = f[2];
        if kind == "c" {
            deleted += 1; // fichier supprimé par l'installation (« whiteout »)
            continue;
        }
        let existed = std::fs::symlink_metadata(&abs).is_ok() && !own.contains(&abs);
        if existed && kind != "d" {
            modified.push(abs.clone());
            continue;
        }
        if !seen.insert(p.clone()) {
            continue;
        }
        let mode = u32::from_str_radix(f[3], 8).unwrap_or(0o644) & 0o7777;
        let staged = stage.join(f[0]).join(rel);
        let mut e = match kind {
            "d" => Entry::dir(if existed { 0o755 } else { mode }, 0),
            "l" => Entry::symlink(f.get(6).copied().unwrap_or(""), 0),
            "f" => {
                let mut file = std::fs::File::open(&staged).with_context(|| staged.display().to_string())?;
                Entry::file(tree.store.add_reader(&mut file)?, mode, 0)
            }
            _ => continue,
        };
        if !matches!(f[4], "root" | "0") && kind != "l" {
            e.user = f[4].to_string();
        }
        if !matches!(f[5], "root" | "0") && kind != "l" {
            e.group = f[5].to_string();
        }
        tree.insert(&p, e);
    }
    // Rien de nouveau (que des dossiers déjà là) : l'installation n'a rien posé.
    if !tree.entries.values().any(|e| !e.is_dir()) {
        bail!("err.capture_empty");
    }
    // Les dossiers déjà présents sur le système ne sont gardés que s'ils contiennent du nouveau.
    let keep: BTreeSet<String> = tree.entries.iter().filter(|(_, e)| !e.is_dir()).flat_map(|(k, _)| {
        let mut v = Vec::new();
        let mut cur = k.as_str();
        while let Some(i) = cur.rfind('/') {
            cur = &cur[..i];
            v.push(cur.to_string());
        }
        v
    }).collect();
    tree.entries.retain(|k, e| !e.is_dir() || keep.contains(k) || std::fs::symlink_metadata(format!("/{k}")).is_err());
    let mut warnings = vec!["warn.capture_done".to_string()];
    if !modified.is_empty() {
        crate::vlog!("capture", "fichiers déjà présents modifiés par l'installation (non repris) : {}", modified.join(", "));
        warnings.push(format!("warn.capture_modified: {}", modified.len()));
    }
    if deleted > 0 {
        warnings.push(format!("warn.capture_deleted: {deleted}"));
    }
    if tree.entries.values().any(|e| e.user != "root" || e.group != "root") {
        warnings.push("warn.non_root_owner".into());
    }
    let e = elf::scan(&tree);
    let meta = Metadata {
        name: package_name(name),
        version: if version.trim().is_empty() { "1.0".into() } else { version.trim().to_string() },
        release: "1".into(),
        arch: e.machine.clone().unwrap_or_else(|| "noarch".into()),
        summary: name.to_string(),
        section: "misc".into(),
        ..Default::default()
    };
    Ok(Package { meta, tree, format: Format::Tar, warnings })
}

/// Supprime le dossier de travail d'une capture.
pub fn cleanup(stage: &Path) {
    if stage.file_name().map(|n| n.to_string_lossy().starts_with("tamga-capture-")).unwrap_or(false) {
        let _ = std::fs::remove_dir_all(stage);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_versions() {
        assert_eq!(split_name_version("hello-2.12.1"), ("hello".to_string(), Some("2.12.1".to_string())));
        assert_eq!(split_name_version("Jeu_v1.3"), ("Jeu".to_string(), Some("1.3".to_string())));
        assert_eq!(split_name_version("Mon Logiciel"), ("Mon Logiciel".to_string(), None));
        assert_eq!(split_name_version("monappli-1.4-installer"), ("monappli".to_string(), Some("1.4".to_string())));
        assert_eq!(split_name_version("jeu-2.0_linux_x64"), ("jeu".to_string(), Some("2.0".to_string())));
        assert_eq!(split_name_version("outil-3.2-1"), ("outil".to_string(), Some("3.2-1".to_string())));
        assert_eq!(package_name("Mon Logiciel!"), "mon-logiciel");
        assert_eq!(layer_root("upper_"), Some("/"));
        assert_eq!(layer_root("upper_usr_local"), Some("/usr/local"));
        assert!(never("var/lib/dpkg/status"));
        assert!(!never("usr/bin/hello"));
    }

    #[test]
    fn program_folder() {
        let d = tempfile::tempdir().unwrap();
        let app = d.path().join("SuperJeu-2.1");
        std::fs::create_dir_all(app.join("data")).unwrap();
        std::fs::write(app.join("SuperJeu"), "#!/bin/sh\necho jeu\n").unwrap();
        crate::osfs::set_mode(&app.join("SuperJeu"), 0o755);
        std::fs::write(app.join("readme.sh"), "#!/bin/sh\n").unwrap();
        crate::osfs::set_mode(&app.join("readme.sh"), 0o755);
        std::fs::write(app.join("data/niveau.txt"), "1").unwrap();
        let info = inspect_folder(&app).unwrap();
        assert_eq!(info.name, "superjeu");
        assert_eq!(info.version, "2.1");
        assert_eq!(info.candidates.first().map(String::as_str), Some("SuperJeu"));
        let pkg = package_folder(&app, &FolderChoice { menu: true, dest: Some("/opt/superjeu".into()), ..Default::default() }).unwrap();
        assert!(pkg.tree.get("opt/superjeu/data/niveau.txt").is_some());
        assert!(pkg.tree.get("usr/bin/superjeu").is_some());
        assert!(pkg.tree.get("usr/share/applications/superjeu.desktop").is_some());
        assert!(pkg.tree.get("usr/share/pixmaps/superjeu.png").is_some());
        assert_eq!(pkg.meta.version, "2.1");
    }
}

/// Fichiers d'un paquet installé (dpkg, rpm, pacman), en chemins absolus. Vide s'il n'est pas installé.
pub fn owned_files(name: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    if name.is_empty() {
        return out;
    }
    for (cmd, args) in [("dpkg-query", vec!["-L", name]), ("rpm", vec!["-ql", name]), ("pacman", vec!["-Qlq", name])] {
        if which(cmd).is_none() {
            continue;
        }
        if let Some((Some(0), text, _)) = crate::distro::run_full(cmd, &args, 30) {
            for l in text.lines() {
                let l = l.trim().trim_end_matches('/');
                if l.starts_with('/') && l.len() > 1 {
                    out.insert(l.to_string());
                }
            }
        }
    }
    out
}

/* ------------------------------------------------------------------ installer depuis le code source */

/// Ce que l'utilisateur a gardé ou changé (« Options avancées ») ; vide : ce que TAMGA a deviné.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct SourceChoices {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub build: Option<String>,
    #[serde(default)]
    pub install: Option<String>,
}

/// Résultat d'« Installer depuis le code source ».
#[derive(Clone, Debug, Serialize)]
pub struct SourceInstalled {
    pub name: String,
    pub version: String,
    /// Paquet fait pour cet ordinateur (gardé dans Téléchargements).
    pub file: String,
    /// Commande d'installation lancée.
    pub command: String,
    /// Commandes installées (« nsxiv »).
    pub programs: Vec<String>,
}

/// Installe un programme depuis son code source, en une fois et avec **un seul mot de passe** :
/// outils et bibliothèques qui manquent, fabrication, installation capturée, paquet pour cet ordinateur,
/// installation par le gestionnaire du système. `say(étape, détail)` : étapes en mots simples
/// (« source.step_needs », « source.step_build », « source.step_capture », « source.step_package »,
/// « source.step_install ») ; `on_line` : lignes des commandes (pour « Détails »).
pub fn install_from_source(g: &CaptureGuess, c: &SourceChoices, sys: &crate::distro::SystemInfo, elevation: crate::install::Elevation, say: &(dyn Fn(&str, &str) + Sync), on_line: &(dyn Fn(String) + Send + Sync)) -> Result<SourceInstalled> {
    let pick = |v: &Option<String>, d: &str| v.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(d).to_string();
    let name = pick(&c.name, &g.name);
    let version = pick(&c.version, &g.version);
    let build = pick(&c.build, &g.build);
    let install = pick(&c.install, &g.install);
    let Some(format) = crate::multi::system_format(sys) else { bail!("err.install_not_here") };
    let wd = PathBuf::from(&g.workdir);
    // Le mot de passe, une seule fois, pour toutes les étapes.
    let _session = crate::rootsession::begin(elevation)?;
    if let Some(m) = crate::sysrepo::Manager::detect(sys) {
        let needs: Vec<crate::builddeps::Need> = g.needs.iter().map(|w| w.need.clone()).collect();
        if !needs.is_empty() {
            say("source.step_needs", &needs.iter().map(|n| n.label()).collect::<Vec<_>>().join(", "));
            let lines = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
            let l2 = lines.clone();
            crate::builddeps::install(&needs, m, elevation, move |l| {
                if let Ok(mut v) = l2.lock() {
                    v.push(l);
                }
            })?;
            for l in lines.lock().map(|v| v.clone()).unwrap_or_default() {
                on_line(l);
            }
        }
    }
    if !build.trim().is_empty() {
        say("source.step_build", &build);
        on_line(format!("$ {build}"));
        build_with_deps(&wd, &build, true, elevation, on_line)?;
    }
    let mut pkg = if let Some(pattern) = &g.artifact {
        // Java (Gradle, Maven) : le .jar fabriqué devient un paquet comme tout programme Java.
        let jar = find_artifact(&wd, pattern)?;
        crate::convert::load(&jar)?
    } else {
        say("source.step_capture", &install);
        on_line(format!("# {install}"));
        let stage = run_capture(&wd, &install, elevation, on_line)?;
        let pkg = collect(&stage, &wd, &name, &version);
        cleanup(&stage);
        pkg?
    };
    if g.kind == "python" && !g.python_requires.is_empty() {
        pkg.meta.depends.extend(python_depends(&g.python_requires, sys));
        pkg.meta.dep_family = sys.family;
    }
    say("source.step_package", format.label());
    let src_path = wd.join(".");
    let (_, elf) = crate::convert::analyze(&pkg, &src_path);
    let opts = crate::convert::ConvertOptions {
        format,
        distro: crate::deps::TargetDistro::ThisSystem,
        meta: Default::default(),
        deps: None,
        include_scripts: false,
        usrmerge: true,
        online: true,
        output: crate::installed::default_dir(),
        compression: None,
        bundle: true,
        bundled: None,
        fixperms: false,
        as_folder: false,
        java_bundle: false,
        snap_strict: false,
        repair: false,
    };
    let made = crate::convert::convert(&pkg, &elf, &opts, sys)?;
    for w in &made.warnings {
        crate::vlog!("source", "avertissement : {w}");
    }
    say("source.step_install", &made.path);
    let plan = crate::install::plan(format, Path::new(&made.path), sys, elevation)?;
    on_line(format!("$ {}", plan.display));
    // Lignes de l'installation affichées au fur et à mesure (install::run veut une fonction 'static).
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let code = std::thread::scope(|sc| {
        let h = sc.spawn(|| crate::install::run(&plan, move |l| {
            let _ = tx.send(l);
        }));
        for l in rx {
            on_line(l);
        }
        h.join().unwrap_or_else(|_| Err(anyhow::anyhow!("err.source_install_failed")))
    })?;
    if code != 0 {
        bail!("err.source_install_failed: {code}");
    }
    let mut programs: Vec<String> = pkg.tree.entries.keys().filter_map(|p| p.trim_start_matches('/').strip_prefix("usr/bin/").map(str::to_string)).filter(|p| !p.is_empty() && !p.contains('/')).collect();
    programs.sort();
    programs.dedup();
    Ok(SourceInstalled { name: pkg.meta.name.clone(), version: pkg.meta.version.clone(), file: made.path, command: plan.display, programs })
}
