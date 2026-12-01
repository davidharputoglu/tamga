//! Installateurs d'autres éditeurs (install4j, IzPack) : leur contenu ne s'obtient qu'en les
//! lançant. TAMGA le fait seulement avec l'accord de l'utilisateur, sans fenêtre, dans un
//! dossier temporaire, sans droits administrateur, avec un dossier personnel temporaire et,
//! si bubblewrap est utilisable, enfermé (système en lecture seule, sans Internet ni fichiers
//! personnels). Le programme installé est ensuite rangé dans /opt/<nom>.
//! Running third-party installers unattended in a sandbox, then packaging the result.

use crate::model::Package;
use crate::tree::{Entry, Kind, Tree};
use anyhow::{bail, Context, Result};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// État de bubblewrap sur cette machine.
pub enum Sandbox {
    /// Installé et utilisable : l'installateur sera enfermé.
    On,
    /// Pas installé.
    Missing,
    /// Installé mais bloqué par le système (par exemple la protection AppArmor d'Ubuntu 24.04
    /// sur les « espaces de noms » non privilégiés).
    Blocked(String),
}

impl Sandbox {
    pub fn detect() -> Sandbox {
        match Command::new("bwrap")
            .args(["--ro-bind", "/", "/", "--unshare-all", "--die-with-parent", "true"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
        {
            Err(_) => Sandbox::Missing,
            Ok(o) if o.status.success() => Sandbox::On,
            Ok(o) => Sandbox::Blocked(String::from_utf8_lossy(&o.stderr).trim().to_string()),
        }
    }

    pub fn describe(&self) -> String {
        match self {
            Sandbox::On => "isolé avec bubblewrap (système en lecture seule, sans Internet ni dossier personnel)".to_string(),
            Sandbox::Missing => "bubblewrap absent : isolation limitée aux dossiers temporaires".to_string(),
            Sandbox::Blocked(e) => format!("bubblewrap bloqué par le système ({e}) : isolation limitée aux dossiers temporaires"),
        }
    }

    /// Avertissement affiché sur l'écran du paquet.
    pub fn warning(&self) -> &'static str {
        match self {
            Sandbox::On => "warn.install4j_isolated",
            Sandbox::Missing => "warn.install4j_not_isolated",
            Sandbox::Blocked(_) => "warn.install4j_bwrap_blocked",
        }
    }
}

/// Dossiers temporaires d'une installation.
pub struct Run {
    pub tmp: tempfile::TempDir,
    /// Dossier où l'installateur doit installer le programme.
    pub app: PathBuf,
    /// Dossier personnel temporaire.
    pub home: PathBuf,
    pub ttmp: PathBuf,
    pub sandbox: Sandbox,
}

impl Run {
    pub fn new(prefix: &str) -> Result<Run> {
        let tmp = tempfile::Builder::new().prefix(prefix).tempdir()?;
        let app = tmp.path().join("app");
        let home = tmp.path().join("home");
        let ttmp = tmp.path().join("tmp");
        for d in [&home, &ttmp] {
            std::fs::create_dir_all(d)?;
        }
        Ok(Run { tmp, app, home, ttmp, sandbox: Sandbox::detect() })
    }

    /// Commande qui lance `program pre… <fichier>` (puis les arguments ajoutés ensuite).
    /// Avec bubblewrap : système en lecture seule, dossier personnel et /tmp remplacés par des
    /// dossiers vides, pas d'accès à Internet ; seul le dossier temporaire est modifiable.
    pub fn command(&self, program: &str, pre: &[String], file: &Path, inside_name: &str) -> Result<Command> {
        let tmp = self.tmp.path();
        let mut c = if let Sandbox::On = self.sandbox {
            let inside = tmp.join(inside_name);
            std::fs::File::create(&inside)?;
            let mut c = Command::new("bwrap");
            c.args(["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp"]);
            let mut hide: Vec<PathBuf> = vec!["/run/user".into(), "/media".into(), "/mnt".into(), "/run/media".into()];
            if let Some(h) = std::env::var_os("HOME").map(PathBuf::from) {
                hide.push(h);
            }
            hide.push("/home".into());
            hide.push("/root".into());
            for h in hide {
                if h.is_dir() && h != Path::new("/") && !tmp.starts_with(&h) {
                    c.arg("--tmpfs").arg(&h);
                }
            }
            c.arg("--bind").arg(tmp).arg(tmp);
            c.arg("--ro-bind").arg(file).arg(&inside);
            c.args(["--unshare-all", "--die-with-parent", "--new-session", program]);
            c.args(pre);
            c.arg(&inside);
            c
        } else {
            let mut c = Command::new(program);
            c.args(pre);
            c.arg(file);
            c
        };
        c.env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("XDG_DATA_HOME", self.home.join(".local/share"))
            .env("XDG_CACHE_HOME", self.home.join(".cache"))
            .env("XDG_DESKTOP_DIR", self.home.join("Desktop"))
            .env("TMPDIR", &self.ttmp)
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY");
        Ok(c)
    }

    /// Lance la commande (sortie dans le journal, 20 minutes au plus).
    pub fn execute(&self, mut cmd: Command, label: &'static str) -> Result<()> {
        let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().context("lancement de l'installateur")?;
        let mut readers = Vec::new();
        for out in [child.stdout.take().map(|o| Box::new(o) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|o| Box::new(o) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
            readers.push(std::thread::spawn(move || {
                let mut last = String::new();
                for l in BufReader::new(out).lines().map_while(Result::ok) {
                    crate::vlog!(label, "{l}");
                    if !l.trim().is_empty() {
                        last = l;
                    }
                }
                last
            }));
        }
        let start = Instant::now();
        let status = loop {
            match child.try_wait()? {
                Some(s) => break Some(s),
                None if start.elapsed() > Duration::from_secs(20 * 60) => {
                    let _ = child.kill();
                    break None;
                }
                None => std::thread::sleep(Duration::from_millis(200)),
            }
        };
        let last: Vec<String> = readers.into_iter().filter_map(|t| t.join().ok()).filter(|l| !l.is_empty()).collect();
        match status {
            Some(s) if s.success() => {}
            Some(s) => bail!("err.install4j_failed: code {:?} {}", s.code(), last.join(" | ")),
            None => bail!("err.install4j_failed: délai dépassé / timeout"),
        }
        if !self.app.is_dir() || std::fs::read_dir(&self.app).map(|mut d| d.next().is_none()).unwrap_or(true) {
            bail!("err.install4j_failed: dossier vide / empty folder ({})", last.join(" | "));
        }
        Ok(())
    }
}

/// Copie le dossier installé dans l'arbre, sous `dest` (« opt/nom »), avec le chemin
/// temporaire remplacé par /opt/<nom> dans les petits fichiers texte et les liens.
pub fn walk(root: &Path, dir: &Path, tree: &mut Tree, dest: &str, tmp_path: &str) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for ent in entries {
        let p = ent.path();
        let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().to_string();
        let target = format!("{dest}/{rel}");
        let md = std::fs::symlink_metadata(&p)?;
        let mtime = md.mtime().max(0) as u64;
        let mode = md.mode() & 0o7777;
        if md.file_type().is_symlink() {
            let t = std::fs::read_link(&p)?.to_string_lossy().replace(tmp_path, &format!("/{dest}"));
            tree.insert(&target, Entry::symlink(&t, mtime));
        } else if md.is_dir() {
            tree.insert(&target, Entry::dir(mode | 0o755, mtime));
            walk(root, &p, tree, dest, tmp_path)?;
        } else if md.is_file() {
            if md.len() < 1024 * 1024 {
                let data = std::fs::read(&p)?;
                if !data.contains(&0) && data.windows(tmp_path.len()).any(|w| w == tmp_path.as_bytes()) {
                    let fixed = String::from_utf8_lossy(&data).replace(tmp_path, &format!("/{dest}"));
                    tree.add_file_bytes(&target, fixed.as_bytes(), mode, mtime)?;
                    continue;
                }
                tree.add_file_bytes(&target, &data, mode, mtime)?;
            } else {
                let mut f = std::fs::File::open(&p)?;
                let blob = tree.store.add_reader(&mut f)?;
                tree.insert(&target, Entry::file(blob, mode, mtime));
            }
        }
    }
    Ok(())
}

/// Commandes dans /usr/bin pour les lanceurs (scripts exécutables) du dossier principal et
/// de bin/. Retourne leurs chemins.
pub fn add_launchers(tree: &mut Tree, dest: &str) -> Vec<String> {
    let now = crate::tarutil::now();
    let launchers: Vec<String> = tree
        .entries
        .iter()
        .filter(|(p, e)| {
            // Seulement ce qui est dans /opt/<nom>/ (pas les dossiers parents).
            let Some(rel) = p.strip_prefix(&format!("{dest}/")) else { return false };
            let depth_ok = !rel.contains('/') || (rel.starts_with("bin/") && rel.matches('/').count() == 1);
            let lower = rel.to_ascii_lowercase();
            depth_ok && e.is_file() && e.mode & 0o111 != 0 && !lower.contains("uninstall") && !lower.ends_with(".so") && !lower.ends_with(".bat") && !lower.ends_with(".cmd")
        })
        .filter(|(_, e)| match &e.kind {
            Kind::File(b) => tree.store.read_all(b).map(|d| d.starts_with(b"#!")).unwrap_or(false),
            _ => false,
        })
        .map(|(p, _)| p.clone())
        .collect();
    for l in &launchers {
        let base = l.rsplit('/').next().unwrap_or(l);
        let cmd = crate::java::tech_name(base.trim_end_matches(".sh"));
        let link = format!("usr/bin/{cmd}");
        if !cmd.is_empty() && tree.get(&link).is_none() {
            tree.insert(&link, Entry::symlink(&format!("/{l}"), now));
        }
    }
    launchers
}

/// Entrées de menu : celles que l'installateur a créées dans le dossier personnel temporaire
/// et celles rangées dans le dossier du programme. Sans les raccourcis du désinstallateur.
pub fn add_menu_entries(tree: &mut Tree, run: &Run, dest: &str, id: &str) -> Result<usize> {
    let now = crate::tarutil::now();
    let app_s = run.app.to_string_lossy().to_string();
    let mut texts: Vec<String> = Vec::new();
    for dir in [run.home.join(".local/share/applications"), run.home.join("Desktop"), run.home.join(".gnome/apps")] {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().map(|e| e == "desktop").unwrap_or(false) {
                texts.push(std::fs::read_to_string(&p).unwrap_or_default().replace(&app_s, &format!("/{dest}")));
            }
        }
    }
    let inner: Vec<String> = tree.entries.iter().filter(|(p, e)| e.is_file() && p.starts_with(&format!("{dest}/")) && p.ends_with(".desktop")).map(|(p, _)| p.clone()).collect();
    for p in inner {
        if let Ok(d) = tree.read(&p) {
            texts.push(String::from_utf8_lossy(&d).to_string());
        }
    }
    let mut n = 0;
    let mut seen = std::collections::HashSet::new();
    for text in texts {
        if text.lines().any(|l| l.starts_with("Name") && l.to_lowercase().contains("uninstall")) || text.to_lowercase().contains(&format!("/{dest}/uninstall")) {
            continue;
        }
        let name_line = text.lines().find(|l| l.starts_with("Name=")).unwrap_or("").to_string();
        if !seen.insert(name_line) {
            continue;
        }
        n += 1;
        let file = if n == 1 { format!("{id}.desktop") } else { format!("{id}-{n}.desktop") };
        tree.add_file_bytes(&format!("usr/share/applications/{file}"), text.as_bytes(), 0o644, now)?;
    }
    Ok(n)
}

/// Le programme installé contient-il son propre Java ?
pub fn has_own_java(tree: &Tree, dest: &str) -> bool {
    tree.entries.keys().any(|k| k.starts_with(&format!("{dest}/")) && (k.ends_with("/bin/java") && k.contains("jre") || k.ends_with("/lib/server/libjvm.so")))
}

/// Version minimale de Java d'après les .jar du programme (8 au moins).
pub fn java_version(pkg_tree: &Tree, dest: &str) -> u32 {
    let mut v = 8;
    for (p, e) in pkg_tree.entries.iter() {
        if !p.starts_with(&format!("{dest}/")) || !p.ends_with(".jar") || p.contains("/jre/") {
            continue;
        }
        let Kind::File(b) = &e.kind else { continue };
        if b.size > 64 * 1024 * 1024 {
            continue;
        }
        if let Some(s) = pkg_tree.store.open(b).ok().and_then(|f| crate::java::scan_reader(f).ok()) {
            v = v.max(s.min_version);
        }
    }
    v
}

/// Termine le paquet : Java en dépendance (ou inclus s'il l'est déjà), architecture.
pub fn java_info(pkg: &mut Package, dest: &str, title: &str) {
    let bundled = has_own_java(&pkg.tree, dest);
    let min = java_version(&pkg.tree, dest);
    pkg.meta.java = Some(crate::java::JavaInfo { min_version: min, gui: true, jar: dest.to_string(), title: title.to_string(), bundled, external: true });
}
