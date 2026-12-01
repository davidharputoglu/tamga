//! Installateurs créés par install4j (fichiers .sh / .run de nombreux programmes Java).
//! Leur contenu est compressé dans le format propre à install4j : la seule façon de le
//! récupérer est de lancer l'installateur en mode silencieux (« -q »), ce que TAMGA fait
//! uniquement avec l'accord de l'utilisateur (réglage dans « Paramètres »), dans un dossier
//! temporaire, sans droits administrateur et avec un dossier personnel temporaire — et, si
//! bubblewrap est installé, enfermé (système en lecture seule, sans Internet ni fichiers personnels).
//! install4j installers: run unattended in a sandbox-like temporary directory, then packaged.

use crate::model::{Format, Metadata, Package};
use crate::repos::Progress;
use crate::tree::{Entry, Kind, Tree};
use anyhow::{bail, Context, Result};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Le début du fichier ressemble-t-il à un installateur install4j ?
pub fn is_install4j(head: &[u8]) -> bool {
    let has = |m: &[u8]| head.windows(m.len()).any(|w| w == m);
    has(b"INSTALL4J_JAVA_HOME_OVERRIDE") || has(b"INSTALL4J_ADD_VM_PARAMS") || (has(b"install4j") && has(b"sfx_dir_name"))
}

/// Attribut XML `name="valeur"` cherché dans un texte (fichier i4jparams.conf).
fn xml_attr(text: &str, name: &str) -> Option<String> {
    let key = format!("{name}=\"");
    let i = text.find(&key)? + key.len();
    let j = text[i..].find('"')? + i;
    let v = text[i..j].replace("&amp;", "&").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">");
    (!v.trim().is_empty()).then_some(v)
}

/// « MonProgramme_unix_2_4_1.sh » → (« MonProgramme », « 2.4.1 »).
fn name_from_file(stem: &str) -> (String, Option<String>) {
    let s = stem.trim_end_matches(".sh").trim_end_matches(".run");
    for marker in ["_unix_", "_linux_", "_linux-x64_", "_linux-aarch64_", "-linux-", "_Linux_"] {
        if let Some(i) = s.find(marker) {
            let ver = s[i + marker.len()..].replace('_', ".");
            let ver = ver.trim_matches('.').to_string();
            return (s[..i].to_string(), (!ver.is_empty() && ver.chars().next().unwrap().is_ascii_digit()).then_some(ver));
        }
    }
    (s.to_string(), None)
}

/// État de bubblewrap sur cette machine.
enum Sandbox {
    /// Installé et utilisable : l'installateur sera enfermé.
    On,
    /// Pas installé.
    Missing,
    /// Installé mais bloqué par le système (par exemple la protection AppArmor d'Ubuntu 24.04
    /// sur les « espaces de noms » non privilégiés).
    Blocked(String),
}

fn bwrap_state() -> Sandbox {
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

/// Commande qui lance l'installateur. Avec bubblewrap, il est enfermé : système en lecture
/// seule, dossier personnel et /tmp remplacés par des dossiers vides, pas d'accès à Internet ;
/// seul le dossier temporaire de TAMGA est modifiable.
fn installer_command(path: &Path, tmp: &Path, sandbox: bool) -> Result<Command> {
    if !sandbox {
        let mut c = Command::new("sh");
        c.arg(path);
        return Ok(c);
    }
    let setup = tmp.join("setup.sh");
    std::fs::File::create(&setup)?;
    let mut c = Command::new("bwrap");
    c.args(["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp"]);
    let mut hide: Vec<std::path::PathBuf> = vec!["/run/user".into(), "/media".into(), "/mnt".into(), "/run/media".into()];
    if let Some(h) = std::env::var_os("HOME").map(std::path::PathBuf::from) {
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
    c.arg("--ro-bind").arg(path).arg(&setup);
    c.args(["--unshare-all", "--die-with-parent", "--new-session", "sh"]);
    c.arg(&setup);
    Ok(c)
}

/// Lance l'installateur en mode silencieux et transforme le résultat en paquet
/// (/opt/<nom>, commandes dans /usr/bin, entrées de menu).
pub fn read(path: &Path, progress: Progress) -> Result<Package> {
    let tmp = tempfile::Builder::new().prefix("tamga-install4j-").tempdir()?;
    let app = tmp.path().join("app");
    let home = tmp.path().join("home");
    let ttmp = tmp.path().join("tmp");
    for d in [&home, &ttmp] {
        std::fs::create_dir_all(d)?;
    }
    progress("install4j.running", &path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    let state = bwrap_state();
    let sandbox = matches!(state, Sandbox::On);
    crate::vlog!(
        "install4j",
        "lancement silencieux : sh {} -q -overwrite -dir {} (HOME={}) — {}",
        path.display(),
        app.display(),
        home.display(),
        match &state {
            Sandbox::On => "isolé avec bubblewrap (système en lecture seule, sans Internet ni dossier personnel)".to_string(),
            Sandbox::Missing => "bubblewrap absent : isolation limitée aux dossiers temporaires".to_string(),
            Sandbox::Blocked(e) => format!("bubblewrap bloqué par le système ({e}) : isolation limitée aux dossiers temporaires"),
        }
    );
    let mut child = installer_command(path, tmp.path(), sandbox)?
        .args(["-q", "-overwrite", "-dir"])
        .arg(&app)
        .env("HOME", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share"))
        .env("XDG_CACHE_HOME", home.join(".cache"))
        .env("XDG_DESKTOP_DIR", home.join("Desktop"))
        .env("TMPDIR", &ttmp)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("lancement de l'installateur")?;
    // Sortie de l'installateur → journal.
    let mut readers = Vec::new();
    for out in [child.stdout.take().map(|o| Box::new(o) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|o| Box::new(o) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
        readers.push(std::thread::spawn(move || {
            let mut last = String::new();
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                crate::vlog!("install4j", "{l}");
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
    if !app.is_dir() || std::fs::read_dir(&app).map(|mut d| d.next().is_none()).unwrap_or(true) {
        bail!("err.install4j_failed: dossier vide / empty folder");
    }

    // Nom, version, éditeur.
    let params = std::fs::read_to_string(app.join(".install4j/i4jparams.conf")).unwrap_or_default();
    let stem = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let (fname, fver) = name_from_file(&stem);
    let title = xml_attr(&params, "applicationName").unwrap_or(fname);
    let version = xml_attr(&params, "applicationVersion").or(fver).unwrap_or_else(|| "1.0".into());
    let publisher = xml_attr(&params, "publisherName").unwrap_or_default();
    let url = xml_attr(&params, "publisherURL").unwrap_or_default();
    let id = crate::java::tech_name(&title);
    let dest = format!("opt/{id}");
    let app_s = app.to_string_lossy().to_string();
    let now = crate::tarutil::now();

    // Fichiers installés → /opt/<nom>, avec le chemin temporaire remplacé dans les petits textes.
    let mut tree = Tree::new()?;
    let mut warnings = vec![
        "warn.install4j_ran".to_string(),
        match state {
            Sandbox::On => "warn.install4j_isolated",
            Sandbox::Missing => "warn.install4j_not_isolated",
            Sandbox::Blocked(_) => "warn.install4j_bwrap_blocked",
        }
        .to_string(),
    ];
    walk(&app, &app, &mut tree, &dest, &app_s)?;
    // Le désinstallateur d'install4j supprimerait des fichiers dans le dos du gestionnaire de paquets.
    for un in ["uninstall", "Uninstall"] {
        if tree.entries.remove(&format!("{dest}/{un}")).is_some() {
            warnings.push("warn.install4j_uninstaller".into());
        }
    }
    // Commandes : les lanceurs (scripts exécutables) du dossier principal et de bin/.
    let launchers: Vec<String> = tree
        .entries
        .iter()
        .filter(|(p, e)| {
            // Seulement ce qui est dans /opt/<nom>/ (pas les dossiers parents).
            let Some(rel) = p.strip_prefix(&format!("{dest}/")) else { return false };
            let depth_ok = !rel.contains('/') || (rel.starts_with("bin/") && rel.matches('/').count() == 1);
            depth_ok && e.is_file() && e.mode & 0o111 != 0 && !rel.contains("uninstall") && !rel.ends_with(".so")
        })
        .filter(|(_, e)| match &e.kind {
            Kind::File(b) => tree.store.read_all(b).map(|d| d.starts_with(b"#!")).unwrap_or(false),
            _ => false,
        })
        .map(|(p, _)| p.clone())
        .collect();
    for l in &launchers {
        let base = l.rsplit('/').next().unwrap_or(l);
        let cmd = crate::java::tech_name(base);
        let link = format!("usr/bin/{cmd}");
        if tree.get(&link).is_none() {
            tree.insert(&link, Entry::symlink(&format!("/{l}"), now));
        }
    }
    // Entrées de menu créées par l'installateur dans le dossier personnel temporaire.
    let mut n = 0;
    for dir in [home.join(".local/share/applications"), home.join("Desktop"), home.join(".gnome/apps")] {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for ent in rd.flatten() {
            let p = ent.path();
            if p.extension().map(|e| e == "desktop").unwrap_or(false) {
                let text = std::fs::read_to_string(&p).unwrap_or_default().replace(&app_s, &format!("/{dest}"));
                // Pas de raccourci vers le désinstallateur (retiré du paquet).
                if text.lines().any(|l| l.starts_with("Name") && l.to_lowercase().contains("uninstall")) || text.contains(&format!("/{dest}/uninstall")) {
                    continue;
                }
                n += 1;
                let name = if n == 1 { format!("{id}.desktop") } else { format!("{id}-{n}.desktop") };
                tree.add_file_bytes(&format!("usr/share/applications/{name}"), text.as_bytes(), 0o644, now)?;
            }
        }
    }
    if launchers.is_empty() {
        warnings.push("warn.install4j_no_launcher".into());
    }
    let elf = crate::elf::scan(&tree);
    let meta = Metadata {
        name: id.clone(),
        version,
        release: "1".into(),
        arch: elf.machine.clone().unwrap_or_else(|| "noarch".into()),
        summary: format!("{title} (install4j)"),
        description: format!(
            "{title}{}.\nInstalled by its install4j installer and packaged by TAMGA from {stem}.",
            if publisher.is_empty() { String::new() } else { format!(", by {publisher}") }
        ),
        url,
        section: "java".into(),
        ..Default::default()
    };
    crate::vlog!("install4j", "paquet {} {} : {} fichiers, {} commande(s), {} entrée(s) de menu", meta.name, meta.version, tree.file_count(), launchers.len(), n);
    Ok(Package { meta, tree, format: Format::Tar, warnings })
}

/// Copie le dossier installé dans l'arbre, sous `dest`.
fn walk(root: &Path, dir: &Path, tree: &mut Tree, dest: &str, tmp_path: &str) -> Result<()> {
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
            // Petits fichiers texte : le chemin temporaire devient /opt/<nom>.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_and_names() {
        assert!(is_install4j(b"#!/bin/sh\n\n# Uncomment the following line to override the JVM search sequence\n# INSTALL4J_JAVA_HOME_OVERRIDE=\n"));
        assert!(!is_install4j(b"#!/bin/sh\necho hello\n"));
        assert_eq!(name_from_file("MyApp_unix_2_4_1.sh"), ("MyApp".to_string(), Some("2.4.1".to_string())));
        assert_eq!(name_from_file("tool.sh"), ("tool".to_string(), None));
        let conf = r#"<config><general applicationName="Mon &amp; App" applicationVersion="3.1" publisherName="ACME"/></config>"#;
        assert_eq!(xml_attr(conf, "applicationName").as_deref(), Some("Mon & App"));
        assert_eq!(xml_attr(conf, "applicationVersion").as_deref(), Some("3.1"));
        assert_eq!(xml_attr(conf, "publisherURL"), None);
    }
}
