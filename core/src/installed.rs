//! Logiciels déjà installés : liste, et paquet refait à partir des fichiers du système.
//! Already installed software: list, and a package rebuilt from the system's own files.
//!
//! TAMGA lit la base du gestionnaire de paquets (dpkg, rpm ou pacman) : les informations
//! du paquet, la liste de ses fichiers, ses fichiers de configuration et ses scripts. Les
//! fichiers eux-mêmes sont copiés depuis le disque, tels qu'ils sont maintenant (réglages
//! modifiés compris). Le paquet obtenu passe ensuite par la conversion habituelle : on
//! peut refaire le fichier d'origine (.deb sur Linux Mint…) ou un autre format.
//! Rien n'est modifié sur le système : TAMGA ne fait que lire.

use crate::distro::which;
use crate::model::{Dependency, Format, Metadata, Op, Package, ScriptStyle, Scripts};
use crate::tree::{Entry, Tree};
use crate::version;
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Gestionnaire de paquets du système.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Manager {
    Dpkg,
    Rpm,
    Pacman,
}

impl Manager {
    /// Format des paquets de ce gestionnaire.
    pub fn format(self) -> Format {
        match self {
            Manager::Dpkg => Format::Deb,
            Manager::Rpm => Format::Rpm,
            Manager::Pacman => Format::Arch,
        }
    }
}

/// Un logiciel installé, tel que la liste le montre.
#[derive(Clone, Debug, Serialize)]
pub struct Installed {
    /// Ce qu'il faut donner à `load` (nom, avec l'architecture si besoin).
    pub id: String,
    pub name: String,
    pub version: String,
    pub arch: String,
    pub summary: String,
    /// Taille installée, en octets.
    pub size: u64,
    /// A une entrée dans le menu des applications (fichier .desktop).
    pub app: bool,
}

/// Résultat de la liste.
#[derive(Clone, Debug, Serialize)]
pub struct InstalledList {
    pub manager: Option<Manager>,
    pub items: Vec<Installed>,
}

const PACMAN_DB: &str = "/var/lib/pacman/local";
/// Programmes installés par un installateur .sh de TAMGA : liste de leurs fichiers.
const TAMGA_DB: &str = "/var/lib/tamga";
const DPKG_INFO: &str = "/var/lib/dpkg/info";

/// Le gestionnaire de paquets de cet ordinateur.
pub fn manager() -> Option<Manager> {
    if Path::new("/var/lib/dpkg/status").is_file() && which("dpkg-query").is_some() {
        return Some(Manager::Dpkg);
    }
    if which("rpm").is_some() && (Path::new("/var/lib/rpm").is_dir() || Path::new("/usr/lib/sysimage/rpm").is_dir()) {
        return Some(Manager::Rpm);
    }
    if Path::new(PACMAN_DB).is_dir() {
        return Some(Manager::Pacman);
    }
    None
}

fn run(cmd: &str, args: &[&str]) -> Result<String> {
    let out = Command::new(cmd).args(args).env("LC_ALL", "C.UTF-8").output().with_context(|| format!("{cmd} introuvable"))?;
    if !out.status.success() && out.stdout.is_empty() {
        bail!("{cmd} : {}", String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Fichiers .desktop du menu des applications.
fn desktop_files() -> Vec<String> {
    let mut v = Vec::new();
    if let Ok(rd) = std::fs::read_dir("/usr/share/applications") {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "desktop").unwrap_or(false) {
                v.push(p.to_string_lossy().into_owned());
            }
        }
    }
    v.sort();
    v
}

/// Liste des logiciels installés, applications du menu d'abord.
pub fn list() -> Result<InstalledList> {
    let m = manager();
    let mut items = match m {
        Some(Manager::Dpkg) => list_dpkg()?,
        Some(Manager::Rpm) => list_rpm()?,
        Some(Manager::Pacman) => list_pacman()?,
        None => Vec::new(),
    };
    items.extend(list_tamga());
    items.sort_by(|a, b| b.app.cmp(&a.app).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    Ok(InstalledList { manager: m, items })
}

/// Sortie de `dpkg-query -W` (champs séparés par des tabulations).
pub fn parse_dpkg_list(text: &str, apps: &BTreeSet<String>, native: &str) -> Vec<Installed> {
    let mut v = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 6 || !f[0].starts_with("ii") {
            continue;
        }
        let (name, ver, arch) = (f[1], f[2], f[3]);
        // Paquets en plusieurs architectures (libc6:i386…) : on garde l'architecture dans l'id.
        let id = if arch != native && arch != "all" && !arch.is_empty() { format!("{name}:{arch}") } else { name.to_string() };
        v.push(Installed {
            app: apps.contains(name) || apps.contains(&id),
            id,
            name: name.to_string(),
            version: ver.to_string(),
            arch: version::canonical_arch(arch),
            summary: f[5].to_string(),
            size: f[4].trim().parse::<u64>().unwrap_or(0) * 1024,
        });
    }
    v
}

fn list_dpkg() -> Result<Vec<Installed>> {
    let native = run("dpkg", &["--print-architecture"]).unwrap_or_default().trim().to_string();
    let text = run("dpkg-query", &["-W", "-f", "${db:Status-Abbrev}\t${Package}\t${Version}\t${Architecture}\t${Installed-Size}\t${binary:Summary}\n"])?;
    // Paquets qui ont un fichier dans le menu : « paquet1, paquet2: /chemin ».
    let mut apps = BTreeSet::new();
    let desk = desktop_files();
    if !desk.is_empty() {
        let mut args = vec!["-S"];
        args.extend(desk.iter().map(String::as_str));
        if let Ok(out) = run("dpkg-query", &args) {
            for line in out.lines() {
                if let Some((pkgs, _)) = line.split_once(": ") {
                    for p in pkgs.split(',') {
                        let p = p.trim();
                        apps.insert(p.to_string());
                        apps.insert(p.split(':').next().unwrap_or(p).to_string());
                    }
                }
            }
        }
    }
    Ok(parse_dpkg_list(&text, &apps, &native))
}

fn list_rpm() -> Result<Vec<Installed>> {
    let text = run("rpm", &["-qa", "--qf", "%{NAME}\t%{EPOCH}\t%{VERSION}\t%{RELEASE}\t%{ARCH}\t%{SIZE}\t%{SUMMARY}\n"])?;
    let mut apps = BTreeSet::new();
    let desk = desktop_files();
    if !desk.is_empty() {
        let mut args = vec!["-qf", "--qf", "%{NAME}\n"];
        args.extend(desk.iter().map(String::as_str));
        if let Ok(out) = run("rpm", &args) {
            for l in out.lines() {
                if !l.contains(' ') {
                    apps.insert(l.trim().to_string());
                }
            }
        }
    }
    let mut v = Vec::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 7 || f[0].starts_with("gpg-pubkey") {
            continue;
        }
        let ver = if f[1] == "(none)" || f[1].is_empty() { format!("{}-{}", f[2], f[3]) } else { format!("{}:{}-{}", f[1], f[2], f[3]) };
        let arch = if f[4] == "(none)" { "noarch" } else { f[4] };
        let full = format!("{}-{}-{}.{}", f[0], f[2], f[3], arch);
        *seen.entry(f[0].to_string()).or_default() += 1;
        v.push(Installed {
            id: full,
            name: f[0].to_string(),
            version: ver,
            arch: version::canonical_arch(arch),
            summary: f[6].to_string(),
            size: f[5].parse().unwrap_or(0),
            app: apps.contains(f[0]),
        });
    }
    Ok(v)
}

/// Fichier « desc » de pacman : sections %NOM% suivies de leurs valeurs.
pub fn parse_pacman_desc(text: &str) -> BTreeMap<String, Vec<String>> {
    let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut cur: Option<String> = None;
    for line in text.lines() {
        if line.starts_with('%') && line.ends_with('%') && line.len() > 2 {
            cur = Some(line.trim_matches('%').to_string());
            m.entry(cur.clone().unwrap()).or_default();
        } else if line.is_empty() {
            cur = None;
        } else if let Some(c) = &cur {
            m.get_mut(c).unwrap().push(line.to_string());
        }
    }
    m
}

fn pacman_dirs() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(PACMAN_DB)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.join("desc").is_file()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

fn list_pacman() -> Result<Vec<Installed>> {
    let mut v = Vec::new();
    for dir in pacman_dirs() {
        let desc = parse_pacman_desc(&std::fs::read_to_string(dir.join("desc")).unwrap_or_default());
        let one = |k: &str| desc.get(k).and_then(|x| x.first()).cloned().unwrap_or_default();
        let files = std::fs::read_to_string(dir.join("files")).unwrap_or_default();
        let app = files.lines().any(|l| l.starts_with("usr/share/applications/") && l.ends_with(".desktop"));
        let name = one("NAME");
        if name.is_empty() {
            continue;
        }
        v.push(Installed {
            id: name.clone(),
            name,
            version: one("VERSION"),
            arch: version::canonical_arch(&one("ARCH")),
            summary: one("DESC"),
            size: one("SIZE").parse().unwrap_or(0),
            app,
        });
    }
    Ok(v)
}

/// Fiche « .info » d'un programme installé par un .sh de TAMGA (name=…, version=…, arch=…).
fn tamga_info(name: &str) -> HashMap<String, String> {
    std::fs::read_to_string(Path::new(TAMGA_DB).join(format!("{name}.info")))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('=').map(|(k, v)| (k.trim().to_string(), v.trim().to_string())))
        .collect()
}

fn tamga_files(name: &str) -> Vec<String> {
    std::fs::read_to_string(Path::new(TAMGA_DB).join(format!("{name}.files")))
        .unwrap_or_default()
        .lines()
        .map(|l| l.trim().trim_start_matches("./").trim_matches('/'))
        .filter(|l| !l.is_empty())
        .map(|l| format!("/{l}"))
        .collect()
}

/// Programmes installés par un installateur .sh de TAMGA.
fn list_tamga() -> Vec<Installed> {
    let mut v = Vec::new();
    let Ok(rd) = std::fs::read_dir(TAMGA_DB) else { return v };
    let mut names: Vec<String> = rd
        .flatten()
        .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_suffix(".files")).map(str::to_string))
        .collect();
    names.sort();
    for name in names {
        let info = tamga_info(&name);
        let files = tamga_files(&name);
        let size = files.iter().filter_map(|f| std::fs::symlink_metadata(f).ok()).filter(|m| m.is_file()).map(|m| m.len()).sum();
        v.push(Installed {
            id: format!("tamga:{name}"),
            name: info.get("name").cloned().unwrap_or_else(|| name.clone()),
            version: info.get("version").cloned().unwrap_or_default(),
            arch: version::canonical_arch(info.get("arch").map(String::as_str).unwrap_or("noarch")),
            summary: "TAMGA (.sh)".into(),
            size,
            app: files.iter().any(|f| f.starts_with("/usr/share/applications/") && f.ends_with(".desktop")),
        });
    }
    v
}

/* ------------------------------------------------------------------ paquet refait */

/// Noms des utilisateurs et groupes (pour les fichiers qui n'appartiennent pas à root).
fn id_names(file: &str) -> HashMap<u32, String> {
    let mut m = HashMap::new();
    for line in std::fs::read_to_string(file).unwrap_or_default().lines() {
        let f: Vec<&str> = line.split(':').collect();
        if f.len() > 2 {
            if let Ok(id) = f[2].parse() {
                m.insert(id, f[0].to_string());
            }
        }
    }
    m
}

/// Ce qui n'a pas pu être repris, pour l'avertissement.
#[derive(Default)]
struct Copy {
    unreadable: Vec<String>,
    missing: usize,
    modified: usize,
}

/// Copie les fichiers listés (chemins absolus) depuis le disque dans l'arbre.
fn copy_files(paths: &[String], tree: &mut Tree, config: &BTreeSet<String>, sums: &HashMap<String, String>) -> Copy {
    let users = id_names("/etc/passwd");
    let groups = id_names("/etc/group");
    let mut c = Copy::default();
    // Dossiers qui contiennent d'autres fichiers du paquet. Sur un système « usr fusionné »
    // (Debian 12, Fedora…), /bin, /sbin et /lib sont des liens vers usr/… : pour le paquet,
    // ce sont des dossiers (sinon « bin » serait un lien et « bin/bash » un fichier dedans).
    let mut parents = BTreeSet::new();
    for p in paths {
        let mut q = p.trim().trim_end_matches('/');
        while let Some(i) = q.rfind('/') {
            q = &q[..i];
            if q.is_empty() || !parents.insert(q.to_string()) {
                break;
            }
        }
    }
    for p in paths {
        let p = p.trim();
        if p.is_empty() || p == "/." || p == "/" {
            continue;
        }
        let path = Path::new(p);
        let Ok(md) = std::fs::symlink_metadata(path) else {
            c.missing += 1;
            continue;
        };
        let (mtime, mode) = crate::osfs::file_mtime_mode(path, &md);
        let linked_dir = md.file_type().is_symlink() && parents.contains(p.trim_end_matches('/')) && path.is_dir();
        let mut entry = if linked_dir {
            Entry::dir(0o755, mtime)
        } else if md.file_type().is_symlink() {
            match std::fs::read_link(path) {
                Ok(t) => Entry::symlink(&t.to_string_lossy(), mtime),
                Err(_) => continue,
            }
        } else if md.is_dir() {
            Entry::dir(mode, mtime)
        } else if md.is_file() {
            let blob = std::fs::File::open(path).map_err(anyhow::Error::from).and_then(|mut f| tree.store.add_reader(&mut f));
            match blob {
                Ok(b) => {
                    if let Some(sum) = sums.get(p) {
                        if !config.contains(p) && *sum != b.md5_hex() {
                            c.modified += 1;
                        }
                    }
                    Entry::file(b, mode, mtime)
                }
                Err(_) => {
                    c.unreadable.push(p.to_string());
                    continue;
                }
            }
        } else {
            continue; // tube, périphérique…
        };
        let (uid, gid) = crate::osfs::owner(&md).unwrap_or((0, 0));
        if uid != 0 {
            entry.uid = uid;
            entry.user = users.get(&uid).cloned().unwrap_or_else(|| uid.to_string());
        }
        if gid != 0 {
            entry.gid = gid;
            entry.group = groups.get(&gid).cloned().unwrap_or_else(|| gid.to_string());
        }
        entry.config = config.contains(p);
        tree.insert(p, entry);
    }
    c
}

fn warnings_for(c: &Copy, pkg: &mut Package) {
    pkg.warnings.push("warn.installed_rebuilt".into());
    if !c.unreadable.is_empty() {
        pkg.warnings.push(format!("warn.installed_unreadable: {}", c.unreadable.len()));
        crate::vlog!("installé", "fichiers illisibles sans droits administrateur : {}", c.unreadable.join(", "));
    }
    if c.missing > 0 {
        pkg.warnings.push(format!("warn.installed_missing: {}", c.missing));
    }
    if c.modified > 0 {
        pkg.warnings.push(format!("warn.installed_modified: {}", c.modified));
    }
    if pkg.tree.entries.values().any(|e| e.user != "root" || e.group != "root") {
        pkg.warnings.push("warn.non_root_owner".into());
    }
}

/// Refait le paquet d'un logiciel installé (id donné par `list`).
pub fn load(id: &str) -> Result<Package> {
    let id = id.trim();
    if id.is_empty() || id.starts_with('-') {
        bail!("err.installed_unknown");
    }
    if let Some(name) = id.strip_prefix("tamga:") {
        return load_tamga(name);
    }
    match manager() {
        Some(Manager::Dpkg) => load_dpkg(id),
        Some(Manager::Rpm) => load_rpm(id),
        Some(Manager::Pacman) => load_pacman(id),
        None => bail!("err.installed_no_manager"),
    }
}

fn read_opt(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok().filter(|s| !s.trim().is_empty())
}

fn load_dpkg(id: &str) -> Result<Package> {
    let status = run("dpkg-query", &["-s", id]).map_err(|_| anyhow::anyhow!("err.installed_unknown"))?;
    if status.trim().is_empty() {
        bail!("err.installed_unknown");
    }
    let fields = crate::deb::parse_control(&status);
    let get = |k: &str| fields.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.as_str());
    if !get("Status").map(|s| s.ends_with(" installed")).unwrap_or(false) {
        bail!("err.installed_unknown");
    }
    let name = get("Package").unwrap_or(id).to_string();
    let arch = get("Architecture").unwrap_or("").to_string();
    // Fichiers d'informations : « nom.list » ou « nom:arch.list » (paquets multi-architecture).
    let info = |ext: &str| -> Option<PathBuf> {
        [format!("{name}:{arch}.{ext}"), format!("{name}.{ext}")].into_iter().map(|f| Path::new(DPKG_INFO).join(f)).find(|p| p.is_file())
    };
    let files = run("dpkg-query", &["-L", id])?;
    let paths: Vec<String> = files.lines().map(str::to_string).collect();
    // Fichiers de configuration : « /etc/x somme [obsolete] ».
    let mut config = BTreeSet::new();
    if let Some(conf) = get("Conffiles") {
        for l in conf.lines() {
            let mut it = l.split_whitespace();
            if let (Some(p), Some(_)) = (it.next(), it.next()) {
                if !l.contains(" obsolete") {
                    config.insert(p.to_string());
                }
            }
        }
    }
    // Empreintes d'origine (pour signaler les fichiers modifiés depuis l'installation).
    let mut sums = HashMap::new();
    if let Some(p) = info("md5sums") {
        for l in std::fs::read_to_string(p).unwrap_or_default().lines() {
            if let Some((sum, f)) = l.split_once("  ") {
                sums.insert(format!("/{}", f.trim_start_matches('/')), sum.to_string());
            }
        }
    }
    let script = |ext: &str| info(ext).and_then(|p| read_opt(&p));
    let scripts = Scripts {
        style: ScriptStyle::Deb,
        pre_install: script("preinst"),
        post_install: script("postinst"),
        pre_remove: script("prerm"),
        post_remove: script("postrm"),
        arch_install: None,
    };
    let mut tree = Tree::new()?;
    let c = copy_files(&paths, &mut tree, &config, &sums);
    let meta = crate::deb::metadata_from_control(&fields, scripts);
    let mut pkg = Package { meta, tree, format: Format::Deb, warnings: Vec::new() };
    if info("templates").is_some() || info("config").is_some() {
        pkg.warnings.push("warn.debconf".into());
    }
    warnings_for(&c, &mut pkg);
    Ok(pkg)
}

fn rpm_q(id: &str, qf: &str) -> Result<String> {
    run("rpm", &["-q", "--qf", qf, id])
}

fn rpm_value(s: &str) -> String {
    let s = s.trim_end_matches('\n');
    if s == "(none)" { String::new() } else { s.to_string() }
}

/// Dépendances rpm : lignes « nom<TAB>drapeaux<TAB>version ».
pub fn parse_rpm_deps(text: &str) -> Vec<Dependency> {
    let mut v = Vec::new();
    for l in text.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        let Some(name) = f.first().map(|s| s.trim()).filter(|s| !s.is_empty() && *s != "(none)") else { continue };
        let flags: u32 = f.get(1).and_then(|x| x.trim().parse().ok()).unwrap_or(0);
        if name.starts_with("rpmlib(") || flags & (1 << 24) != 0 {
            continue;
        }
        let ver = f.get(2).map(|s| s.trim()).unwrap_or("");
        match (Op::from_rpm_flags(flags), ver.is_empty() || ver == "(none)") {
            (Some(op), false) => v.push(Dependency::with(name, op, ver)),
            _ => v.push(Dependency::simple(name)),
        }
    }
    v
}

fn load_rpm(id: &str) -> Result<Package> {
    let base = rpm_q(id, "%{NAME}\n%{EPOCH}\n%{VERSION}\n%{RELEASE}\n%{ARCH}\n%{LICENSE}\n%{URL}\n%{PACKAGER}\n%{VENDOR}\n%{GROUP}\n%{SUMMARY}\n")
        .map_err(|_| anyhow::anyhow!("err.installed_unknown"))?;
    let b: Vec<&str> = base.lines().collect();
    if b.len() < 11 || base.contains("is not installed") {
        bail!("err.installed_unknown");
    }
    let name = b[0].to_string();
    let deps = |n: &str, f: &str, v: &str| parse_rpm_deps(&rpm_q(id, &format!("[%{{{n}}}\\t%{{{f}}}\\t%{{{v}}}\\n]")).unwrap_or_default());
    let mut provides = deps("PROVIDENAME", "PROVIDEFLAGS", "PROVIDEVERSION");
    provides.retain(|d| d.name != name && !d.name.starts_with(&format!("{name}(")));
    // Scripts, avec leur interpréteur quand ce n'est pas sh.
    let script = |body: &str, prog: &str| -> Option<String> {
        let body = rpm_value(&rpm_q(id, &format!("%{{{body}}}")).unwrap_or_default());
        if body.trim().is_empty() {
            return None;
        }
        let p = rpm_value(&rpm_q(id, &format!("%{{{prog}}}")).unwrap_or_default());
        if p.is_empty() || p.ends_with("/sh") || p.ends_with("/bash") {
            Some(body)
        } else if p.contains("lua") {
            None
        } else {
            Some(format!("#!{p}\n{body}"))
        }
    };
    let scripts = Scripts {
        style: ScriptStyle::Rpm,
        pre_install: script("PREIN", "PREINPROG"),
        post_install: script("POSTIN", "POSTINPROG"),
        pre_remove: script("PREUN", "PREUNPROG"),
        post_remove: script("POSTUN", "POSTUNPROG"),
        arch_install: None,
    };
    // Fichiers : chemin, drapeaux (1 = configuration, 64 = fantôme) et empreinte.
    let list = rpm_q(id, "[%{FILENAMES}\\t%{FILEFLAGS}\\t%{FILEDIGESTS}\\n]")?;
    let mut paths = Vec::new();
    let mut config = BTreeSet::new();
    for l in list.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        let Some(p) = f.first().filter(|p| p.starts_with('/')) else { continue };
        let flags: u32 = f.get(1).and_then(|x| x.parse().ok()).unwrap_or(0);
        if flags & (1 << 6) != 0 {
            continue; // fichier fantôme : créé par le programme, pas livré
        }
        if flags & 1 != 0 {
            config.insert(p.to_string());
        }
        paths.push(p.to_string());
    }
    let mut tree = Tree::new()?;
    let c = copy_files(&paths, &mut tree, &config, &HashMap::new());
    let suse = b[8].to_lowercase().contains("suse") || Path::new("/etc/SUSE-brand").exists();
    let packager = rpm_value(b[7]);
    let meta = Metadata {
        name: name.clone(),
        version: b[2].to_string(),
        release: b[3].to_string(),
        epoch: rpm_value(b[1]).parse().ok(),
        arch: version::canonical_arch(&rpm_value(b[4])),
        summary: rpm_value(b[10]),
        description: rpm_value(&rpm_q(id, "%{DESCRIPTION}").unwrap_or_default()),
        license: rpm_value(b[5]),
        url: rpm_value(b[6]),
        maintainer: if packager.is_empty() { rpm_value(b[8]) } else { packager },
        section: rpm_value(b[9]),
        depends: deps("REQUIRENAME", "REQUIREFLAGS", "REQUIREVERSION"),
        provides,
        conflicts: deps("CONFLICTNAME", "CONFLICTFLAGS", "CONFLICTVERSION"),
        replaces: deps("OBSOLETENAME", "OBSOLETEFLAGS", "OBSOLETEVERSION"),
        dep_family: Some(if suse { crate::model::Family::Suse } else { crate::model::Family::Fedora }),
        scripts,
        origin_format: Some(Format::Rpm),
        java: None,
    };
    let mut pkg = Package { meta, tree, format: Format::Rpm, warnings: Vec::new() };
    warnings_for(&c, &mut pkg);
    Ok(pkg)
}

fn load_pacman(id: &str) -> Result<Package> {
    let dir = pacman_dirs()
        .into_iter()
        .find(|d| {
            let desc = parse_pacman_desc(&std::fs::read_to_string(d.join("desc")).unwrap_or_default());
            desc.get("NAME").and_then(|x| x.first()).map(|n| n == id).unwrap_or(false)
        })
        .context("err.installed_unknown")?;
    let desc = parse_pacman_desc(&std::fs::read_to_string(dir.join("desc"))?);
    let one = |k: &str| desc.get(k).and_then(|x| x.first()).cloned().unwrap_or_default();
    let all = |k: &str| desc.get(k).cloned().unwrap_or_default();
    let deps = |k: &str| -> Vec<Dependency> { all(k).iter().filter_map(|d| Dependency::parse_any(d)).collect() };
    let files = parse_pacman_desc(&std::fs::read_to_string(dir.join("files")).unwrap_or_default());
    let paths: Vec<String> = files.get("FILES").cloned().unwrap_or_default().into_iter().map(|p| format!("/{}", p.trim_end_matches('/'))).collect();
    let mut config = BTreeSet::new();
    for b in files.get("BACKUP").cloned().unwrap_or_default() {
        if let Some((p, _)) = b.split_once('\t') {
            config.insert(format!("/{p}"));
        }
    }
    let install = read_opt(&dir.join("install"));
    let mut tree = Tree::new()?;
    let c = copy_files(&paths, &mut tree, &config, &HashMap::new());
    let (epoch, ver, rel) = version::split_pacman_version(&one("VERSION"));
    let meta = Metadata {
        name: one("NAME"),
        version: ver,
        release: rel,
        epoch,
        arch: version::canonical_arch(&one("ARCH")),
        summary: one("DESC"),
        description: String::new(),
        license: all("LICENSE").join(" AND "),
        url: one("URL"),
        maintainer: one("PACKAGER"),
        section: all("GROUPS").first().cloned().unwrap_or_default(),
        depends: deps("DEPENDS"),
        provides: deps("PROVIDES"),
        conflicts: deps("CONFLICTS"),
        replaces: deps("REPLACES"),
        dep_family: Some(crate::model::Family::Arch),
        scripts: Scripts {
            style: if install.is_some() { ScriptStyle::Arch } else { ScriptStyle::None },
            arch_install: install,
            ..Default::default()
        },
        origin_format: Some(Format::Arch),
        java: None,
    };
    let mut pkg = Package { meta, tree, format: Format::Arch, warnings: Vec::new() };
    warnings_for(&c, &mut pkg);
    Ok(pkg)
}

/// Programme installé par un .sh de TAMGA : ses fichiers, son nom, sa version.
/// Les dépendances seront retrouvées à partir de ses programmes (comme pour un .sh).
fn load_tamga(name: &str) -> Result<Package> {
    if name.contains('/') || name.starts_with('.') {
        bail!("err.installed_unknown");
    }
    let files = tamga_files(name);
    if files.is_empty() {
        bail!("err.installed_unknown");
    }
    let info = tamga_info(name);
    let (epoch, ver, rel) = version::split_deb_version(info.get("version").map(String::as_str).unwrap_or("0"));
    let mut tree = Tree::new()?;
    let c = copy_files(&files, &mut tree, &BTreeSet::new(), &HashMap::new());
    let meta = Metadata {
        name: info.get("name").cloned().unwrap_or_else(|| name.to_string()),
        version: ver,
        release: rel,
        epoch,
        arch: version::canonical_arch(info.get("arch").map(String::as_str).unwrap_or("noarch")),
        origin_format: Some(Format::Sh),
        ..Default::default()
    };
    let mut pkg = Package { meta, tree, format: Format::Sh, warnings: Vec::new() };
    warnings_for(&c, &mut pkg);
    Ok(pkg)
}

/// Dossier proposé pour enregistrer le paquet refait : Téléchargements, sinon le dossier personnel.
pub fn default_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let cfg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".config"));
    if let Ok(text) = std::fs::read_to_string(cfg.join("user-dirs.dirs")) {
        for l in text.lines() {
            if let Some(v) = l.strip_prefix("XDG_DOWNLOAD_DIR=") {
                let v = v.trim().trim_matches('"').replace("$HOME", &home.to_string_lossy());
                let p = PathBuf::from(v);
                if p.is_dir() {
                    return p;
                }
            }
        }
    }
    for d in ["Downloads", "Téléchargements"] {
        if home.join(d).is_dir() {
            return home.join(d);
        }
    }
    home
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpkg_list_lines() {
        let text = "ii \thtop\t3.3.0-4build1\tamd64\t412\tinteractive processes viewer\n\
                    rc \told\t1.0\tamd64\t10\tremoved, config left\n\
                    ii \tlibc6\t2.39-0ubuntu8\ti386\t12000\tGNU C Library\n\
                    ii \tfonts-dejavu\t2.37-8\tall\t20\tfonts\n";
        let apps: BTreeSet<String> = ["htop".to_string()].into();
        let v = parse_dpkg_list(text, &apps, "amd64");
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].id, "htop");
        assert!(v[0].app);
        assert_eq!(v[0].arch, "x86_64");
        assert_eq!(v[0].size, 412 * 1024);
        assert_eq!(v[1].id, "libc6:i386");
        assert_eq!(v[2].id, "fonts-dejavu");
        assert_eq!(v[2].arch, "noarch");
    }

    #[cfg(unix)]
    #[test]
    fn linked_system_folder_is_a_folder() {
        // Comme /bin → usr/bin sur Debian 12 : « bin » doit rester un dossier dans le paquet.
        let d = tempfile::tempdir().unwrap();
        let root = d.path().to_string_lossy().to_string();
        std::fs::create_dir_all(d.path().join("usr/bin")).unwrap();
        std::fs::write(d.path().join("usr/bin/outil"), b"#!/bin/sh\n").unwrap();
        std::os::unix::fs::symlink("usr/bin", d.path().join("bin")).unwrap();
        std::os::unix::fs::symlink("outil", d.path().join("usr/bin/lien")).unwrap();
        let mut tree = Tree::new().unwrap();
        let paths = vec![format!("{root}/bin"), format!("{root}/bin/outil"), format!("{root}/usr/bin/lien")];
        let c = copy_files(&paths, &mut tree, &BTreeSet::new(), &HashMap::new());
        assert_eq!(c.missing, 0);
        let rel = root.trim_start_matches('/');
        assert!(matches!(tree.get(&format!("{rel}/bin")).unwrap().kind, crate::tree::Kind::Dir));
        assert!(matches!(tree.get(&format!("{rel}/bin/outil")).unwrap().kind, crate::tree::Kind::File(_)));
        // Un lien ordinaire reste un lien.
        assert!(matches!(tree.get(&format!("{rel}/usr/bin/lien")).unwrap().kind, crate::tree::Kind::Symlink(_)));
    }

    #[test]
    fn pacman_desc() {
        let d = parse_pacman_desc("%NAME%\nhtop\n\n%VERSION%\n1:3.3.0-1\n\n%DEPENDS%\nncurses\nlibnl\n\n");
        assert_eq!(d["NAME"], vec!["htop"]);
        assert_eq!(d["DEPENDS"], vec!["ncurses", "libnl"]);
    }

    #[test]
    fn rpm_deps() {
        // 8 = EQUAL, 12 = GREATER|EQUAL, 1<<24 = rpmlib
        let v = parse_rpm_deps("libc.so.6()(64bit)\t16384\t\nncurses-libs\t12\t6.4\nrpmlib(PayloadIsZstd)\t16777224\t5.4.18-1\n(none)\t0\t\n");
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].name, "libc.so.6()(64bit)");
        assert_eq!(v[1].op, Some(Op::Ge));
        assert_eq!(v[1].version.as_deref(), Some("6.4"));
    }

    #[test]
    fn tamga_sh_records() {
        // Fiche et liste écrites par un installateur .sh de TAMGA.
        let info: HashMap<String, String> = "name=bonjour\nversion=1.0-1\narch=x86_64\n"
            .lines()
            .filter_map(|l| l.split_once('=').map(|(k, v)| (k.to_string(), v.to_string())))
            .collect();
        assert_eq!(info["version"], "1.0-1");
        assert_eq!(version::split_deb_version("1.0-1"), (None, "1.0".to_string(), "1".to_string()));
        assert!(load("tamga:../etc").is_err());
    }

    /// Sur une machine Debian / Ubuntu / Mint : le paquet de dpkg lui-même est refait.
    #[test]
    fn rebuild_an_installed_package() {
        if manager() != Some(Manager::Dpkg) {
            return;
        }
        let list = list().unwrap();
        assert!(list.items.iter().any(|i| i.name == "dpkg"));
        let pkg = load("dpkg").unwrap();
        assert_eq!(pkg.meta.name, "dpkg");
        assert!(pkg.tree.get("usr/bin/dpkg").map(|e| e.is_file()).unwrap_or(false));
        assert!(pkg.meta.scripts.post_install.is_some());
        assert!(pkg.warnings.iter().any(|w| w == "warn.installed_rebuilt"));
        assert!(load("ce-paquet-n-existe-pas").is_err());
    }
}
