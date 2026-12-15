//! Flatpak : création et lecture des fichiers .flatpak (« bundles »).
//! Flatpak: writing and reading .flatpak bundles.
//!
//! Un Flatpak contient l'application (dans /app) et compte sur une base commune, le « runtime »
//! (ici org.freedesktop.Platform 25.08, téléchargé depuis Flathub à l'installation).
//!  - Écriture : TAMGA range le paquet dans /app (usr/bin → /app/bin…), ajoute les bibliothèques qui
//!    ne sont pas dans le runtime (prises sur cet ordinateur, comme pour une AppImage), un lanceur,
//!    l'entrée de menu et l'icône, les droits d'accès (fenêtres, son, réseau, dossier personnel),
//!    puis l'outil officiel `flatpak` scelle le tout (build-export, build-bundle). Le format d'un
//!    bundle (OSTree) n'est pas écrit à la main : il faut donc flatpak sur l'ordinateur.
//!  - Lecture : `flatpak` installe le bundle dans un dossier temporaire (sans son runtime) ; TAMGA
//!    en fait un paquet : le contenu dans /opt/<nom>, une commande et l'entrée de menu. Un Flatpak
//!    fait par TAMGA retrouve ses chemins d'origine (/usr/…).

use crate::appimage::{add_host_libs_except, desktop_and_icon, desktop_fields, main_program, multiarch};
use crate::model::{Format, Metadata, Package};
use crate::tree::{Entry, Kind, Tree};
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Runtime utilisé (Flathub) et sa glibc.
/// Base (« runtime ») d'un Flatpak, sur Flathub.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Runtime {
    pub id: &'static str,
    pub sdk: &'static str,
    pub branch: &'static str,
}
/// Base commune (Freedesktop SDK 25.08, glibc 2.42) : programmes en terminal, SDL, X11…
pub const FREEDESKTOP: Runtime = Runtime { id: "org.freedesktop.Platform", sdk: "org.freedesktop.Sdk", branch: "25.08" };
/// GNOME 50 (sur Freedesktop 25.08) : programmes GTK 3 ou 4.
pub const GNOME: Runtime = Runtime { id: "org.gnome.Platform", sdk: "org.gnome.Sdk", branch: "50" };
/// KDE / Qt 6.10 (sur Freedesktop 25.08).
pub const KDE6: Runtime = Runtime { id: "org.kde.Platform", sdk: "org.kde.Sdk", branch: "6.10" };
/// KDE / Qt 5.15 (sur Freedesktop 25.08).
pub const KDE5: Runtime = Runtime { id: "org.kde.Platform", sdk: "org.kde.Sdk", branch: "5.15-25.08" };
/// glibc de ces bases (toutes sur Freedesktop 25.08).
const RUNTIME_GLIBC: &str = "2.42";

/// La base qui convient aux programmes du paquet : GNOME pour GTK, KDE pour Qt, sinon Freedesktop.
pub fn choose_runtime(needed: &std::collections::BTreeMap<String, std::collections::BTreeSet<String>>) -> Runtime {
    let has = |p: &str| needed.keys().any(|so| so.starts_with(p));
    if crate::snap::uses_gtk(needed) {
        GNOME
    } else if has("libQt6") || has("libKF6") {
        KDE6
    } else if has("libQt5") || has("libKF5") {
        KDE5
    } else {
        FREEDESKTOP
    }
}

/// Bibliothèques fournies par la base choisie : pas ajoutées au Flatpak.
fn in_runtime(rt: Runtime, so: &str) -> bool {
    match rt {
        r if r == GNOME => crate::snap::gnome_stack(so),
        r if r == KDE6 => so.starts_with("libQt6") || so.starts_with("libKF6") || crate::snap::gnome_stack(so) && !so.starts_with("libgtk") && !so.starts_with("libgdk-3") && !so.starts_with("libadwaita"),
        r if r == KDE5 => so.starts_with("libQt5") || so.starts_with("libKF5") || crate::snap::gnome_stack(so) && !so.starts_with("libgtk") && !so.starts_with("libgdk-3") && !so.starts_with("libadwaita"),
        _ => false,
    }
}
/// Fichier qui dit au bundle où trouver le runtime.
const FLATHUB_REPO: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";
/// Lanceur et bibliothèques ajoutés par TAMGA (dans /app).
const LAUNCHER: &str = "bin/tamga-launch";
const LIBS: &str = "lib/tamga";
const LDCONF: &str = "etc/ld.so.conf";
const BRANCH: &str = "stable";

/* ------------------------------------------------------------------ noms */

/// Processeur au sens de Flatpak (le runtime existe pour x86_64 et aarch64).
pub fn flatpak_arch(arch: &str) -> Option<&'static str> {
    match crate::version::canonical_arch(arch).as_str() {
        "x86_64" => Some("x86_64"),
        "aarch64" => Some("aarch64"),
        _ => None,
    }
}

/// Identifiant de l'application : « local.tamga.<nom> » (trois parties, lettres, chiffres et _).
pub fn app_id(meta: &Metadata) -> String {
    let mut n: String = meta.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    if n.is_empty() || n.starts_with(|c: char| c.is_ascii_digit()) {
        n = format!("app_{n}");
    }
    format!("local.tamga.{n}")
}

/// Nom de fichier : « nom-1.2-1-x86_64.flatpak ».
pub fn file_name(meta: &Metadata) -> String {
    let v = crate::version::deb_version(meta);
    let v = v.split_once(':').map(|(_, r)| r.to_string()).unwrap_or(v);
    let arch = flatpak_arch(&meta.arch).unwrap_or("noarch");
    format!("{}-{v}-{arch}.flatpak", crate::version::deb_name(&meta.name))
}

/// Compare deux versions de glibc (« 2.39 » < « 2.42 »).
fn glibc_newer(a: &str, b: &str) -> bool {
    let p = |s: &str| s.split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    p(a) > p(b)
}

/// L'outil flatpak de cet ordinateur.
fn flatpak_tool() -> Result<PathBuf> {
    if cfg!(windows) {
        bail!("err.flatpak_windows");
    }
    crate::distro::which("flatpak").map(PathBuf::from).context("err.flatpak_tool")
}

/// Lance flatpak ; en cas d'échec, la fin de ce qu'il a écrit.
fn run(cmd: &mut Command) -> Result<String> {
    crate::vlog!("flatpak", "{:?}", cmd);
    let out = cmd.output().context("err.flatpak_tool")?;
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    if !out.status.success() {
        let tail: Vec<&str> = text.lines().rev().take(6).collect();
        bail!("err.flatpak_failed: {}", tail.into_iter().rev().collect::<Vec<_>>().join(" / "));
    }
    Ok(text)
}

/// Écrit un arbre de fichiers dans un dossier (droits et liens compris).
fn write_tree(t: &Tree, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    for (p, e) in t.entries.iter() {
        let dest = dir.join(p);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        match &e.kind {
            Kind::Dir => {
                std::fs::create_dir_all(&dest)?;
                crate::osfs::set_mode(&dest, (e.mode & 0o7777) | 0o700);
            }
            Kind::Symlink(target) => {
                let _ = std::fs::remove_file(&dest);
                crate::osfs::symlink(target, &dest)?;
            }
            Kind::File(b) => {
                std::fs::copy(t.store.path(b), &dest)?;
                crate::osfs::set_mode(&dest, (e.mode & 0o777) | 0o600);
            }
        }
    }
    Ok(())
}

/// Chemin dans /app d'un fichier du paquet : /usr/bin/x → bin/x ; /etc/x, /opt/x… gardent leur nom.
fn app_path(p: &str) -> Option<String> {
    if p == "usr" {
        return None;
    }
    Some(p.strip_prefix("usr/").unwrap_or(p).to_string()).filter(|s| !s.is_empty())
}

/* ------------------------------------------------------------------ chemins écrits en dur */

/// Dossiers de /usr qu'un programme peut désigner par un chemin écrit en dur.
const RELOC_DIRS: [&str; 5] = ["share", "lib", "libexec", "bin", "sbin"];

/// Beaucoup de programmes cherchent leurs fichiers à un chemin fixé à la compilation
/// (« /usr/share/galculator/ui/main_frame.ui »). Dans un Flatpak, /usr est la base (le runtime) et
/// les fichiers du programme sont dans /app : ces chemins sont réécrits dans les programmes et les
/// scripts, « /usr/share/x » → « /app/share/x » (même longueur, le programme n'est pas déplacé).
/// Seuls les chemins vers un dossier ou un fichier que le paquet contient sont touchés.
/// Retourne le nombre de fichiers modifiés.
fn relocate(app: &mut Tree) -> Result<usize> {
    let ours = |prefix: &str, name: &str| -> bool {
        if name.is_empty() || (prefix == "lib" && (name == "tamga" || name.contains("-linux-gnu"))) {
            return false;
        }
        app.get(&format!("{prefix}/{name}")).is_some()
    };
    let mut changed: Vec<(String, Vec<u8>, u32, u64)> = Vec::new();
    for (p, e) in app.entries.iter() {
        let Kind::File(b) = &e.kind else { continue };
        if b.size < 8 || b.size > 512 * 1024 * 1024 {
            continue;
        }
        let mut head = [0u8; 4];
        let ok = app.store.open(b).and_then(|mut f| Ok(std::io::Read::read_exact(&mut f, &mut head)?)).is_ok();
        if !ok || !(head == *b"\x7fELF" || head.starts_with(b"#!")) {
            continue;
        }
        let mut data = app.store.read_all(b)?;
        if relocate_bytes(&mut data, &ours) > 0 {
            changed.push((p.clone(), data, e.mode, e.mtime));
        }
    }
    let n = changed.len();
    for (p, data, mode, mtime) in changed {
        crate::vlog!("flatpak", "/app/{p} : chemins /usr réécrits vers /app");
        app.add_file_bytes(&p, &data, mode, mtime)?;
    }
    Ok(n)
}

/// Remplace « /usr/<dossier>/<nom> » par « /app/<dossier>/<nom> » quand `ours(dossier, nom)`.
fn relocate_bytes(data: &mut [u8], ours: &dyn Fn(&str, &str) -> bool) -> usize {
    let path_char = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b'+' | b'@');
    let mut count = 0;
    let mut i = 0;
    while let Some(off) = data[i..].windows(5).position(|w| w == b"/usr/") {
        let at = i + off;
        i = at + 5;
        // Début d'un chemin (et non la fin d'un autre : « /opt/x/usr/share »).
        if at > 0 && (path_char(data[at - 1]) || data[at - 1] == b'/') {
            continue;
        }
        let rest = &data[at + 5..];
        let seg = |s: &[u8]| s.iter().take_while(|c| path_char(**c)).count();
        let l1 = seg(rest);
        if l1 == 0 || rest.get(l1) != Some(&b'/') {
            continue;
        }
        let prefix = String::from_utf8_lossy(&rest[..l1]).into_owned();
        if !RELOC_DIRS.contains(&prefix.as_str()) {
            continue;
        }
        let l2 = seg(&rest[l1 + 1..]);
        let name = String::from_utf8_lossy(&rest[l1 + 1..l1 + 1 + l2]).into_owned();
        if ours(&prefix, &name) {
            data[at + 1..at + 4].copy_from_slice(b"app");
            count += 1;
        }
    }
    count
}

/* ------------------------------------------------------------------ écriture */

/// Écrit le Flatpak. Retourne les avertissements.
pub fn write(meta: &Metadata, tree: &Tree, glibc: Option<&str>, out: &Path, sys: &crate::distro::SystemInfo) -> Result<Vec<String>> {
    let tool = flatpak_tool()?;
    let host = crate::version::canonical_arch(&sys.arch);
    let arch = crate::version::canonical_arch(&meta.arch);
    let arch = if arch == "noarch" { host.clone() } else { arch };
    let Some(farch) = flatpak_arch(&arch) else { bail!("err.flatpak_arch: {arch}") };
    if arch != host {
        // flatpak build-export n'accepte que le processeur de cet ordinateur.
        bail!("err.flatpak_other_arch: {arch}");
    }
    let Some((main, desktop_path)) = main_program(tree, meta) else { bail!("err.flatpak_no_program") };
    let id = app_id(meta);
    let mut warnings = vec![format!("warn.flatpak_made: {id}")];
    let rt0 = choose_runtime(&crate::elf::scan(tree).needed);
    if rt0 != FREEDESKTOP {
        warnings.push(format!("warn.flatpak_runtime: {}//{}", rt0.id, rt0.branch));
    }
    // L'application dans /app : usr/… → …, liens absolus vers /usr → /app.
    let mut app = tree.clone_shallow();
    app.entries = BTreeMap::new();
    for (p, e) in tree.entries.iter() {
        let Some(np) = app_path(p) else { continue };
        let mut e = e.clone();
        if let Kind::Symlink(t) = &e.kind {
            if let Some(rest) = t.strip_prefix("/usr/") {
                e = Entry::symlink(&format!("/app/{rest}"), e.mtime);
            }
        }
        app.entries.insert(np, e);
    }
    let moved = relocate(&mut app)?;
    if moved > 0 {
        crate::vlog!("flatpak", "chemins /usr → /app réécrits dans {moved} programme(s)");
    }
    let rt = choose_runtime(&crate::elf::scan(tree).needed);
    let libs = add_host_libs_except(&mut app, LIBS, &arch, sys, &|so| in_runtime(rt, so))?;
    if libs.added > 0 {
        warnings.push(format!("warn.selfcontained_libs: {}", libs.added));
    }
    if !libs.missing.is_empty() {
        warnings.push(format!("warn.selfcontained_missing: {}", libs.missing.len()));
    }
    if let Some(g) = glibc.filter(|g| glibc_newer(g, RUNTIME_GLIBC)) {
        warnings.push(format!("warn.flatpak_glibc: {g}"));
    }
    let main_app = format!("/app/{}", app_path(&main).unwrap_or(main.clone()));
    let multi = multiarch(&arch);
    let launcher = format!(
        "#!/bin/sh\n# Lanceur créé par TAMGA / launcher created by TAMGA\n\
         export LD_LIBRARY_PATH=\"/app/{LIBS}:/app/lib:/app/lib/{multi}:/app/lib64${{LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}}\"\n\
         export PATH=\"/app/bin:/app/sbin:$PATH\"\n\
         {electron}exec \"{main_app}\" \"$@\"\n",
        electron = crate::electron::launcher_flag(&main_app)
    );
    app.add_file_bytes(LAUNCHER, launcher.as_bytes(), 0o755, 0)?;
    // Chemins des bibliothèques pour toutes les commandes du Flatpak (« flatpak run --command=… »),
    // pas seulement le programme principal : flatpak les lit dans /app/etc/ld.so.conf.
    app.add_file_bytes(LDCONF, format!("/app/{LIBS}\n/app/lib/{multi}\n/app/lib64\n").as_bytes(), 0o644, 0)?;

    let work = tempfile::tempdir()?;
    let build = work.path().join("build");
    write_tree(&app, &build.join("files"))?;
    // Droits d'accès : fenêtres, son, réseau, cartes graphiques, dossier personnel.
    let metadata = format!(
        "[Application]\nname={id}\nruntime={}/{farch}/{}\nsdk={}/{farch}/{}\ncommand=tamga-launch\n\n\
         [Context]\nshared=network;ipc;\nsockets=x11;wayland;pulseaudio;\ndevices=dri;\nfilesystems=home;\n",
        rt.id, rt.branch, rt.sdk, rt.branch
    );
    std::fs::write(build.join("metadata"), metadata)?;
    // Le dossier « export » (même vide) dit à flatpak que l'application est prête (build-finish).
    std::fs::create_dir_all(build.join("export"))?;
    // Entrée de menu et icône (seulement pour un programme qui a son entrée de menu).
    let di = desktop_and_icon(tree, meta, &main, desktop_path)?;
    // Fiche AppStream : nom, résumé et version (affichés par les logithèques, relus par TAMGA).
    let x = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
    let title = desktop_fields(&di.desktop).get("Name").cloned().unwrap_or_else(|| meta.name.clone());
    let summary = if meta.summary.trim().is_empty() { title.clone() } else { meta.summary.trim().to_string() };
    let description: String = meta.description.split("\n\n").filter(|p| !p.trim().is_empty()).map(|p| format!("    <p>{}</p>\n", x(p.trim()))).collect();
    let metainfo = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- Créé par TAMGA / created by TAMGA -->\n<component type=\"{}\">\n  <id>{id}</id>\n  <name>{}</name>\n  <summary>{}</summary>\n  <metadata_license>CC0-1.0</metadata_license>\n  <description>\n{}  </description>\n{}  <releases>\n    <release version=\"{}\"/>\n  </releases>\n  <custom>\n    <value key=\"TAMGA::name\">{}</value>\n  </custom>\n</component>\n",
        if di.own_desktop { "desktop-application" } else { "console-application" },
        x(&title),
        x(&summary),
        if description.is_empty() { format!("    <p>{}</p>\n", x(&summary)) } else { description },
        if di.own_desktop { format!("  <launchable type=\"desktop-id\">{id}.desktop</launchable>\n") } else { String::new() },
        x(&crate::version::deb_version(meta).split_once(':').map(|(_, r)| r.to_string()).unwrap_or_else(|| crate::version::deb_version(meta))),
        x(&meta.name)
    );
    std::fs::create_dir_all(build.join("files/share/metainfo"))?;
    std::fs::write(build.join(format!("files/share/metainfo/{id}.metainfo.xml")), metainfo)?;
    if di.own_desktop {
        let export = build.join("export/share");
        let mut d = String::new();
        let mut inside = false;
        for l in di.desktop.lines() {
            let t = l.trim();
            if t.starts_with('[') {
                inside = t == "[Desktop Entry]";
            }
            if t.starts_with("Exec=") {
                let args: Vec<&str> = t["Exec=".len()..].split_whitespace().skip(1).collect();
                d.push_str(&format!("Exec=tamga-launch{}{}\n", if args.is_empty() { "" } else { " " }, args.join(" ")));
            } else if inside && t.starts_with("Icon=") {
                d.push_str(&format!("Icon={id}\n"));
            } else if inside && t.starts_with("TryExec=") {
                continue;
            } else {
                d.push_str(l);
                d.push('\n');
            }
        }
        std::fs::create_dir_all(export.join("applications"))?;
        std::fs::write(export.join(format!("applications/{id}.desktop")), d)?;
        // Une icône PNG du paquet est préférée : flatpak ne sait vérifier une icône SVG que si
        // l'ordinateur a de quoi lire le SVG (librsvg).
        let png = if di.icon_ext == "svg" {
            tree.entries
                .iter()
                .filter(|(p, _)| (p.starts_with("usr/share/icons/") || p.starts_with("usr/share/pixmaps/")) && p.ends_with(&format!("/{}.png", di.icon_name)))
                .max_by_key(|(_, e)| e.size())
                .and_then(|(_, e)| match &e.kind {
                    Kind::File(b) => tree.store.read_all(b).ok(),
                    _ => None,
                })
        } else {
            None
        };
        let (sub, ext, data) = if di.icon_ext == "svg" && png.is_none() {
            ("scalable".to_string(), "svg", di.icon_data.clone())
        } else {
            // Icône carrée de 256 pixels (flatpak vérifie la taille).
            let src = png.as_deref().unwrap_or(&di.icon_data);
            let img = crate::icons::load(src).unwrap_or_else(|_| crate::icons::generated(&meta.summary));
            ("256x256".to_string(), "png", crate::icons::png(&img, 256)?)
        };
        let icons = export.join(format!("icons/hicolor/{sub}/apps"));
        std::fs::create_dir_all(&icons)?;
        std::fs::write(icons.join(format!("{id}.{ext}")), data)?;
    }
    // Scellé par flatpak : un dépôt local, puis le fichier .flatpak.
    let repo = work.path().join("repo");
    let export = |sandbox: bool| {
        let mut c = Command::new(&tool);
        c.arg("build-export");
        if !sandbox {
            c.arg("--disable-sandbox");
        }
        c.arg(format!("--arch={farch}")).arg(&repo).arg(&build).arg(BRANCH);
        run(&mut c)
    };
    // Sans bac à sable d'abord (le vérificateur d'icônes en demande un, souvent refusé dans un conteneur).
    if let Err(e) = export(false).or_else(|_| export(true)) {
        // Icône refusée (SVG que cet ordinateur ne sait pas lire…) : le Flatpak est fait sans elle.
        if format!("{e:#}").contains("not a valid icon") {
            let _ = std::fs::remove_dir_all(build.join("export/share/icons"));
            let _ = std::fs::remove_dir_all(&repo);
            export(false).or_else(|_| export(true))?;
            warnings.push("warn.flatpak_no_icon".into());
        } else {
            return Err(e);
        }
    }
    if out.exists() {
        std::fs::remove_file(out)?;
    }
    run(Command::new(&tool).arg("build-bundle").arg(format!("--arch={farch}")).arg(format!("--runtime-repo={FLATHUB_REPO}")).arg(&repo).arg(out).arg(&id).arg(BRANCH))?;
    Ok(warnings)
}

/* ------------------------------------------------------------------ lecture */

/// Lit un fichier .flatpak sans l'installer sur le système et en fait un paquet installable.
pub fn read(path: &Path) -> Result<Package> {
    let tool = flatpak_tool()?;
    let work = tempfile::tempdir()?;
    let user = work.path().join("installation");
    std::fs::create_dir_all(&user)?;
    let abs = std::fs::canonicalize(path)?;
    // Installation dans un dossier temporaire, sans le runtime : seulement pour en lire le contenu.
    run(Command::new(&tool)
        .env("FLATPAK_USER_DIR", &user)
        .env("FLATPAK_SYSTEM_HELPER_ON_SESSION", "1")
        .args(["install", "--user", "--noninteractive", "--no-deps", "--no-related", "-y", "--bundle"])
        .arg(&abs))
    .map_err(|e| anyhow::anyhow!("err.flatpak_bad: {e:#}"))?;
    // installation/app/<id>/<arch>/<branche>/active/{metadata,files,export}
    let app_dir = user.join("app");
    let id = std::fs::read_dir(&app_dir).ok().and_then(|mut d| d.next()).and_then(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).context("err.flatpak_bad")?;
    let mut active = None;
    for arch in std::fs::read_dir(app_dir.join(&id))?.flatten() {
        for branch in std::fs::read_dir(arch.path())?.flatten() {
            let a = branch.path().join("active");
            if a.join("metadata").is_file() {
                active = Some(a);
            }
        }
    }
    let active = active.context("err.flatpak_bad")?;
    let meta_text = std::fs::read_to_string(active.join("metadata"))?;
    let mut ini: BTreeMap<String, String> = BTreeMap::new();
    let mut group = String::new();
    for l in meta_text.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            group = l.trim_matches(['[', ']']).to_string();
        } else if let Some((k, v)) = l.split_once('=') {
            ini.insert(format!("{group}/{}", k.trim()), v.trim().to_string());
        }
    }
    let command = ini.get("Application/command").cloned().unwrap_or_default();
    let runtime = ini.get("Application/runtime").cloned().unwrap_or_default();
    let files = active.join("files");
    let ours = files.join(LAUNCHER).is_file();
    let mut name = crate::capture::package_name(id.rsplit('.').next().unwrap_or(&id));
    // Métadonnées d'AppStream (nom, version, résumé) si le Flatpak en a.
    let mut summary = String::new();
    let mut version = String::new();
    let unx = |s: &str| s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&");
    for f in [files.join(format!("share/metainfo/{id}.metainfo.xml")), files.join(format!("share/metainfo/{id}.appdata.xml")), files.join(format!("share/appdata/{id}.appdata.xml"))] {
        if let Ok(x) = std::fs::read_to_string(&f) {
            let tag = |t: &str| x.split(&format!("<{t}>")).nth(1).and_then(|r| r.split(&format!("</{t}>")).next()).map(|s| unx(s.trim()));
            summary = tag("summary").unwrap_or_default();
            version = x.split("<release ").nth(1).and_then(|r| r.split("version=\"").nth(1)).and_then(|r| r.split('"').next()).map(unx).unwrap_or_default();
            if let Some(n) = x.split("<value key=\"TAMGA::name\">").nth(1).and_then(|r| r.split('<').next()) {
                name = unx(n.trim());
            }
            break;
        }
    }
    let mut tree = Tree::new()?;
    let dest = format!("opt/{name}");
    // Un Flatpak fait par TAMGA retrouve ses chemins d'origine (/app/bin → /usr/bin…).
    let place = |rel: &str| -> Option<String> {
        if ours {
            // Ce que TAMGA a ajouté : lanceur, bibliothèques, fiche AppStream.
            if rel == LAUNCHER || rel == LDCONF || rel == LIBS || rel.starts_with(&format!("{LIBS}/")) || rel == format!("share/metainfo/{id}.metainfo.xml") {
                return None;
            }
            let top = rel.split('/').next().unwrap_or("");
            Some(if ["etc", "opt", "var", "srv"].contains(&top) { rel.to_string() } else { format!("usr/{rel}") })
        } else {
            Some(format!("{dest}/{rel}"))
        }
    };
    let mut stack = vec![(files.clone(), String::new())];
    while let Some((dir, rel)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let r = if rel.is_empty() { n } else { format!("{rel}/{n}") };
            // « .ref » : marque posée par flatpak, pas un fichier du programme.
            if r == ".ref" {
                continue;
            }
            let Ok(md) = std::fs::symlink_metadata(e.path()) else { continue };
            let (mtime, mode) = crate::osfs::mtime_mode(&md);
            let Some(target) = place(&r) else { continue };
            if md.file_type().is_symlink() {
                if let Ok(t) = std::fs::read_link(e.path()) {
                    let t = t.to_string_lossy().into_owned();
                    let t = match t.strip_prefix("/app/") {
                        Some(rest) if ours => format!("/usr/{rest}"),
                        Some(rest) => format!("/{dest}/{rest}"),
                        None => t,
                    };
                    tree.insert(&target, Entry::symlink(&t, mtime));
                }
            } else if md.is_dir() {
                tree.insert(&target, Entry::dir(mode | 0o755, mtime));
                stack.push((e.path(), r));
            } else if md.is_file() {
                let mut f = std::fs::File::open(e.path())?;
                let b = tree.store.add_reader(&mut f)?;
                tree.insert(&target, Entry::file(b, mode | 0o444, mtime));
            }
        }
    }
    let mut warnings = Vec::new();
    if !ours {
        warnings.push(format!("warn.flatpak_read: {runtime}"));
        let cmd = if command.starts_with('/') { command.replacen("/app/", &format!("/{dest}/"), 1) } else { format!("/{dest}/bin/{command}") };
        let launcher = format!(
            "#!/bin/sh\n# Créé par TAMGA à partir d'un Flatpak / created by TAMGA from a Flatpak\n\
             export FLATPAK_ID={id}\n\
             export LD_LIBRARY_PATH=\"/{dest}/lib:/{dest}/lib64${{LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}}\"\n\
             export PATH=\"/{dest}/bin:$PATH\"\n\
             export XDG_DATA_DIRS=\"/{dest}/share:${{XDG_DATA_DIRS:-/usr/local/share:/usr/share}}\"\n\
             exec \"{cmd}\" \"$@\"\n"
        );
        tree.add_file_bytes(&format!("usr/bin/{name}"), launcher.as_bytes(), 0o755, 0)?;
    }
    // Entrées de menu et icônes exportées (export/share/…) : vers /usr/share.
    let export = active.join("export/share");
    let mut stack = vec![(export.clone(), String::new())];
    while let Some((dir, rel)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let r = if rel.is_empty() { n } else { format!("{rel}/{n}") };
            let p = std::fs::canonicalize(e.path()).unwrap_or(e.path());
            if p.is_dir() {
                stack.push((p, r));
            } else if p.is_file() && (r.starts_with("applications/") || r.starts_with("icons/")) {
                let mut data = std::fs::read(&p)?;
                if r.ends_with(".desktop") {
                    let text = String::from_utf8_lossy(&data).into_owned();
                    let mut outd = String::new();
                    for l in text.lines() {
                        let t = l.trim();
                        if t.starts_with("Exec=") {
                            // « flatpak run … --command=x id args » → la commande de TAMGA
                            let args: Vec<&str> = t.split_whitespace().skip_while(|a| *a != id.as_str()).skip(1).collect();
                            outd.push_str(&format!("Exec=/usr/bin/{name}{}{}\n", if args.is_empty() { "" } else { " " }, args.join(" ")));
                        } else if t.starts_with("X-Flatpak") || t.starts_with("TryExec=") {
                            continue;
                        } else {
                            outd.push_str(l);
                            outd.push('\n');
                        }
                    }
                    data = outd.into_bytes();
                }
                // Fait par TAMGA : le menu d'origine est déjà dans files/share (→ /usr/share).
                if ours && r.starts_with("applications/") {
                    continue;
                }
                tree.add_file_bytes(&format!("usr/share/{r}"), &data, 0o644, 0)?;
            }
        }
    }
    let e = crate::elf::scan(&tree);
    let _ = desktop_fields;
    let (_, upstream, rev) = crate::version::split_deb_version(if version.is_empty() { "1.0" } else { &version });
    let meta = Metadata {
        name,
        version: upstream,
        release: if rev.is_empty() { "1".into() } else { rev },
        arch: e.machine.clone().unwrap_or_else(|| "noarch".into()),
        summary: if summary.is_empty() { id.clone() } else { summary },
        section: "misc".into(),
        origin_format: Some(Format::Flatpak),
        ..Default::default()
    };
    Ok(Package { meta, tree, format: Format::Flatpak, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relocation() {
        let ours = |p: &str, n: &str| (p == "share" && n == "galculator") || (p == "lib" && n == "galculator");
        let mut d = b"\0/usr/share/galculator/ui/main_frame.ui\0/usr/share/locale\0/opt/x/usr/share/galculator\0/usr/lib/galculator\0/usr/lib/x86_64-linux-gnu\0".to_vec();
        assert_eq!(relocate_bytes(&mut d, &ours), 2);
        let s = String::from_utf8_lossy(&d);
        assert!(s.contains("\0/app/share/galculator/ui/main_frame.ui\0"));
        assert!(s.contains("\0/usr/share/locale\0"));
        assert!(s.contains("/opt/x/usr/share/galculator"));
        assert!(s.contains("\0/app/lib/galculator\0"));
        assert!(s.contains("/usr/lib/x86_64-linux-gnu"));
    }

    #[test]
    fn names() {
        let m = Metadata { name: "super-jeu".into(), version: "2.1".into(), release: "1".into(), arch: "x86_64".into(), ..Default::default() };
        assert_eq!(app_id(&m), "local.tamga.super_jeu");
        assert_eq!(file_name(&m), "super-jeu-2.1-1-x86_64.flatpak");
        let m2 = Metadata { name: "7zip".into(), ..m.clone() };
        assert_eq!(app_id(&m2), "local.tamga.app_7zip");
        assert_eq!(flatpak_arch("armv7"), None);
        assert_eq!(app_path("usr/bin/x").as_deref(), Some("bin/x"));
        assert_eq!(app_path("etc/x.conf").as_deref(), Some("etc/x.conf"));
        assert_eq!(app_path("usr"), None);
        assert!(glibc_newer("2.43", "2.42") && !glibc_newer("2.39", "2.42") && !glibc_newer("2.42", "2.42"));
    }

    /// Paquet → Flatpak → paquet (seulement si flatpak est installé sur cet ordinateur).
    #[test]
    fn round_trip() {
        if crate::distro::which("flatpak").is_none() || cfg!(windows) {
            eprintln!("flatpak absent : test passé");
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let meta = Metadata { name: "bonjour".into(), version: "1.0".into(), release: "2".into(), arch: "noarch".into(), summary: "Bonjour".into(), ..Default::default() };
        let pkg = crate::convert::package_from_parts(
            meta,
            &[
                ("usr/bin/bonjour", b"#!/bin/sh\necho bonjour\n", 0o755),
                ("usr/share/applications/bonjour.desktop", b"[Desktop Entry]\nType=Application\nName=Bonjour\nExec=bonjour %U\nIcon=bonjour\nCategories=Utility;\n", 0o644),
                ("usr/share/bonjour/data.txt", b"x", 0o644),
            ],
            Format::Deb,
        )
        .unwrap();
        let sys = crate::distro::SystemInfo::detect();
        let out = d.path().join("bonjour.flatpak");
        let w = write(&pkg.meta, &pkg.tree, None, &out, &sys).unwrap();
        assert!(w.iter().any(|x| x == "warn.flatpak_made: local.tamga.bonjour"));
        assert!(out.is_file() && std::fs::metadata(&out).unwrap().len() > 100);
        assert_eq!(crate::detect::detect(&out), crate::detect::Detected::Package(Format::Flatpak));
        let back = read(&out).unwrap();
        assert_eq!(back.meta.name, "bonjour");
        assert_eq!((back.meta.version.as_str(), back.meta.release.as_str(), back.meta.summary.as_str()), ("1.0", "2", "Bonjour"));
        assert!(back.tree.get("usr/.ref").is_none());
        assert!(back.tree.get("usr/share/metainfo/local.tamga.bonjour.metainfo.xml").is_none());
        assert!(back.tree.get("usr/bin/bonjour").map(|e| e.mode & 0o111 != 0).unwrap_or(false), "{:?}", back.tree.entries.keys().collect::<Vec<_>>());
        assert!(back.tree.get("usr/share/bonjour/data.txt").is_some());
        assert!(back.tree.get("usr/share/applications/bonjour.desktop").is_some());
        assert!(back.tree.get("usr/bin/tamga-launch").is_none() && back.tree.get("bin/tamga-launch").is_none());
    }
}
