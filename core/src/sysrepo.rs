//! Confier un logiciel suivi au gestionnaire de mises à jour du système (Logithèque, Discover,
//! gestionnaire de mises à jour de Mint, apt, dnf, zypper, pacman) : ses nouvelles versions arrivent
//! alors avec celles du système, sans passer par TAMGA.
//!
//!  - **Mode natif** : le dépôt de l'éditeur est fait pour ce système (dépôt APT sur Debian / Ubuntu /
//!    Mint, dépôt RPM sur Fedora / openSUSE) et sa clé a été importée. TAMGA l'ajoute à la
//!    configuration du système avec cette clé, comme le ferait l'installation officielle.
//!  - **Mode local** : dans tous les autres cas (paquet publié seulement en .deb alors que le système est
//!    Fedora, projet GitHub, fichier de mises à jour d'Electron, simple lien…). TAMGA tient un dépôt
//!    local, /var/lib/tamga/depot, déclaré au gestionnaire de paquets. Un service système
//!    (« tamga-depot », sous un utilisateur sans droits qui porte le même nom) vérifie les nouvelles
//!    versions, les télécharge, les vérifie, les convertit pour ce système, les range dans le dépôt et
//!    refait la liste de ses paquets. Le gestionnaire de mises à jour les voit comme les autres.
//!
//! Tout ce qui demande les droits d'administrateur passe par un seul script, lancé avec pkexec (ou
//! sudo en mode texte) : il pose les fichiers, vérifie que le gestionnaire de paquets accepte le dépôt,
//! et défait tout en cas d'échec. « Reprendre » enlève ce que TAMGA a ajouté ; le logiciel reste installé.
//!
//! Hand a followed program over to the system's update manager: the publisher's own repository when it
//! suits this system (with their key), otherwise a local repository filled by an unprivileged system
//! service that checks, verifies and converts new versions.

use crate::distro::{which, SystemInfo};
use crate::follow::{self, Followed, Net, Release, Source};
use crate::model::{Family, Format};
use crate::shell::sh_quote as sq;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Logiciels confiés au système : une fiche `<nom>.json` (et la clé `<nom>.key`) par logiciel.
pub const CONF_DIR: &str = "/etc/tamga/suivi";
/// Dossier du service (son « HOME ») et du dépôt local.
pub const HOME: &str = "/var/lib/tamga";
pub const DEPOT: &str = "/var/lib/tamga/depot";
/// État du dépôt local (lisible par tous : l'interface de TAMGA l'affiche).
pub const STATE: &str = "/var/lib/tamga/etat.json";
/// Copie de TAMGA lancée par le service, quand le programme de l'utilisateur n'est pas à l'abri. Dans
/// « libexec » : avec SELinux (Fedora, openSUSE), un programme rangé là a le type des programmes (bin_t)
/// et le service peut aller sur le réseau ; dans « lib », il serait refusé (« Permission denied »).
pub const ENGINE_DIR: &str = "/usr/local/libexec/tamga";
/// Utilisateur (sans droits) et nom du service.
pub const USER: &str = "tamga-depot";
pub const UNIT: &str = "tamga-depot";
/// Nom du dépôt local pour le gestionnaire de paquets.
pub const REPO: &str = "tamga";
const PACMAN_BEGIN: &str = "# TAMGA-DEBUT : depot local des logiciels suivis (rempli par le service tamga-depot)";
const PACMAN_END: &str = "# TAMGA-FIN";
/// Code de sortie du script quand le gestionnaire de paquets refuse le dépôt de l'éditeur.
const CHECK_FAILED: i32 = 3;

/* ------------------------------------------------------------------ modes et gestionnaires */

/// Comment le système reçoit les mises à jour d'un logiciel confié.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Dépôt de l'éditeur ajouté au système, avec sa clé.
    Native,
    /// Dépôt local de TAMGA, rempli par le service tamga-depot.
    Local,
}

/// Gestionnaire de paquets du système.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Manager {
    Apt,
    Dnf,
    Zypper,
    Pacman,
}

impl Manager {
    pub fn detect(sys: &SystemInfo) -> Option<Manager> {
        if cfg!(windows) {
            return None;
        }
        let dnf = which("dnf").is_some() || which("dnf5").is_some();
        match sys.family {
            Some(Family::Debian) => which("apt-get").map(|_| Manager::Apt),
            Some(Family::Fedora) if dnf => Some(Manager::Dnf),
            Some(Family::Fedora) => which("zypper").map(|_| Manager::Zypper),
            Some(Family::Suse) if which("zypper").is_some() => Some(Manager::Zypper),
            Some(Family::Suse) if dnf => Some(Manager::Dnf),
            Some(Family::Arch) => which("pacman").map(|_| Manager::Pacman),
            _ => None,
        }
    }

    /// Format des paquets de ce gestionnaire.
    pub fn format(self) -> Format {
        match self {
            Manager::Apt => Format::Deb,
            Manager::Dnf | Manager::Zypper => Format::Rpm,
            Manager::Pacman => Format::Arch,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Manager::Apt => "apt",
            Manager::Dnf => "dnf",
            Manager::Zypper => "zypper",
            Manager::Pacman => "pacman",
        }
    }

    /// Fichier de la liste des paquets du dépôt local (sa présence dit que le dépôt est prêt).
    fn index_file(self) -> &'static str {
        match self {
            Manager::Apt => "Packages",
            Manager::Dnf | Manager::Zypper => "repodata/repomd.xml",
            Manager::Pacman => "tamga.db",
        }
    }
}

/// Mode choisi pour un logiciel suivi : natif quand le dépôt de l'éditeur est fait pour ce système et
/// que sa clé a été importée (le gestionnaire de paquets vérifiera lui-même les signatures).
pub fn mode_for(f: &Followed, m: Manager) -> Mode {
    match (&f.source, m) {
        (Source::Apt { .. }, Manager::Apt) if f.key => Mode::Native,
        (Source::Rpm { .. }, Manager::Dnf | Manager::Zypper) if f.key => Mode::Native,
        _ => Mode::Local,
    }
}

/* ------------------------------------------------------------------ fiches et état */

/// Fiche d'un logiciel confié au système (/etc/tamga/suivi/<nom>.json).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub source: Source,
    #[serde(default)]
    pub key: bool,
    pub mode: Mode,
    /// Mode natif : le dépôt était déjà dans la configuration du système (fichier qui le déclare,
    /// souvent ajouté par le paquet lui-même, comme ceux de Chrome et de VS Code). TAMGA n'y touche pas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub existing: Option<String>,
}

pub fn entries() -> Vec<Entry> {
    entries_in(Path::new(CONF_DIR))
}

fn entries_in(dir: &Path) -> Vec<Entry> {
    let mut v: Vec<Entry> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
                .filter_map(|e| std::fs::read(e.path()).ok())
                .filter_map(|b| serde_json::from_slice(&b).ok())
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v
}

/// Un logiciel dans le dépôt local.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DepotItem {
    pub id: String,
    /// Version rangée dans le dépôt.
    #[serde(default)]
    pub version: Option<String>,
    /// Simple lien : marque du fichier rangé.
    #[serde(default)]
    pub mark: Option<String>,
    /// Fichiers de ce logiciel dans le dépôt.
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub latest: Option<Release>,
    #[serde(default)]
    pub checked: Option<u64>,
    #[serde(default)]
    pub error: Option<String>,
}

/// État du dépôt local (/var/lib/tamga/etat.json).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DepotState {
    #[serde(default)]
    pub items: Vec<DepotItem>,
    /// Dernière mise à jour du dépôt (secondes depuis 1970).
    #[serde(default)]
    pub updated: Option<u64>,
}

pub fn depot_state() -> Option<DepotState> {
    std::fs::read(STATE).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

/// Ce que l'interface affiche.
#[derive(Clone, Debug, Serialize)]
pub struct Status {
    /// Gestionnaire de paquets du système (aucun : confier au système n'est pas possible ici).
    pub manager: Option<Manager>,
    /// systemd est là (nécessaire au dépôt local).
    pub systemd: bool,
    pub entries: Vec<Entry>,
    pub depot: Option<DepotState>,
}

pub fn status(sys: &SystemInfo) -> Status {
    Status { manager: Manager::detect(sys), systemd: has_systemd(), entries: entries(), depot: depot_state() }
}

fn has_systemd() -> bool {
    Path::new("/run/systemd/system").is_dir() && which("systemctl").is_some()
}

/* ------------------------------------------------------------------ programme lancé par le service */

/// Programme que lance le service : TAMGA lui-même s'il est à l'abri (fichier et dossiers à
/// l'administrateur, comme /usr/bin/tamga), sinon une copie dans /usr/local/lib/tamga — un programme
/// que l'utilisateur peut modifier ne doit pas tourner pour le système.
#[derive(Clone, Debug, PartialEq)]
pub struct Engine {
    /// Chemin lancé par le service.
    pub path: String,
    /// Fichier à copier à ce chemin (AppImage, ou programme dans le dossier personnel).
    pub copy_from: Option<PathBuf>,
    /// AppImage : lancée sans FUSE (« extract and run »), FUSE n'étant pas permis dans le service.
    pub appimage: bool,
}

pub fn engine() -> Result<Engine> {
    if let Some(a) = std::env::var_os("APPIMAGE") {
        return Ok(Engine { path: format!("{ENGINE_DIR}/tamga.AppImage"), copy_from: Some(PathBuf::from(a)), appimage: true });
    }
    let exe = std::env::current_exe().context("programme de TAMGA introuvable")?;
    let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
    if root_owned(&exe) {
        return Ok(Engine { path: exe.to_string_lossy().into_owned(), copy_from: None, appimage: false });
    }
    Ok(Engine { path: format!("{ENGINE_DIR}/tamga"), copy_from: Some(exe), appimage: false })
}

/// Droits d'un fichier ou d'un dossier (sans effet hors de Linux).
#[cfg(unix)]
fn set_mode(p: &Path, mode: u32) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode))?;
    Ok(())
}

#[cfg(not(unix))]
fn set_mode(_: &Path, _: u32) -> Result<()> {
    Ok(())
}

#[cfg(not(unix))]
fn root_owned(_: &Path) -> bool {
    false
}

/// Le fichier et tous ses dossiers parents appartiennent à l'administrateur, sans écriture pour les autres.
#[cfg(unix)]
fn root_owned(p: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    let mut cur = Some(p);
    while let Some(c) = cur {
        match std::fs::metadata(c) {
            Ok(m) if m.uid() == 0 && m.mode() & 0o022 == 0 => {}
            _ => return false,
        }
        cur = c.parent().filter(|x| !x.as_os_str().is_empty());
    }
    true
}

/* ------------------------------------------------------------------ fichiers de configuration */

/// Service systemd qui remplit le dépôt local (sans droits, dans un bac à sable).
pub fn service_unit(e: &Engine) -> String {
    let mut env = format!("Environment=HOME={HOME} XDG_CONFIG_HOME={HOME}/config XDG_CACHE_HOME=/var/cache/tamga LANG=C.UTF-8\n");
    if e.appimage {
        env.push_str("Environment=APPIMAGE_EXTRACT_AND_RUN=1\n");
    }
    format!(
        "# TAMGA : range les nouvelles versions des logiciels suivis dans le dépôt local ({DEPOT}).\n\
         # Ajouté par TAMGA (Logiciels suivis → Confier au système) ; « Reprendre » l'enlève.\n\
         [Unit]\n\
         Description=TAMGA : nouvelles versions des logiciels suivis (dépôt local)\n\
         Documentation=https://github.com/davidharputoglu/tamga\n\
         Wants=network-online.target\n\
         After=network-online.target\n\
         \n\
         [Service]\n\
         Type=oneshot\n\
         User={USER}\n\
         Group={USER}\n\
         ExecStart=\"{path}\" suivre depot\n\
         {env}\
         StateDirectory=tamga\n\
         StateDirectoryMode=0755\n\
         CacheDirectory=tamga\n\
         UMask=0022\n\
         NoNewPrivileges=yes\n\
         ProtectSystem=strict\n\
         ProtectHome=yes\n\
         PrivateTmp=yes\n\
         PrivateDevices=yes\n\
         ProtectKernelTunables=yes\n\
         ProtectKernelModules=yes\n\
         ProtectControlGroups=yes\n\
         RestrictSUIDSGID=yes\n\
         LockPersonality=yes\n\
         Nice=10\n\
         IOSchedulingClass=idle\n\
         TimeoutStartSec=2h\n",
        path = e.path
    )
}

/// Minuteur : 15 minutes après le démarrage, puis toutes les 6 heures.
pub fn timer_unit() -> String {
    "# TAMGA : vérifie les logiciels suivis confiés au système (dépôt local).\n\
     [Unit]\n\
     Description=TAMGA : vérifier les logiciels suivis (dépôt local)\n\
     \n\
     [Timer]\n\
     OnBootSec=15min\n\
     OnUnitActiveSec=6h\n\
     RandomizedDelaySec=15min\n\
     \n\
     [Install]\n\
     WantedBy=timers.target\n"
        .to_string()
}

/// Déclaration du dépôt local au gestionnaire de paquets : (fichier, contenu). Pour pacman, le
/// contenu est un bloc ajouté à la fin de /etc/pacman.conf.
pub fn local_repo_config(m: Manager) -> (&'static str, String) {
    let head = "# TAMGA : dépôt local des logiciels suivis, rempli par le service tamga-depot.\n# Pour l'enlever : TAMGA → Logiciels suivis → Reprendre (ou « tamga suivre reprendre <nom> »).\n";
    match m {
        Manager::Apt => ("/etc/apt/sources.list.d/tamga.sources", format!("{head}Types: deb\nURIs: file:{DEPOT}\nSuites: ./\nTrusted: yes\n")),
        Manager::Dnf => (
            "/etc/yum.repos.d/tamga.repo",
            format!("{head}[{REPO}]\nname=TAMGA (logiciels suivis)\nbaseurl=file://{DEPOT}\nenabled=1\ngpgcheck=0\nrepo_gpgcheck=0\nmetadata_expire=300\nskip_if_unavailable=1\n"),
        ),
        Manager::Zypper => (
            "/etc/zypp/repos.d/tamga.repo",
            format!("{head}[{REPO}]\nname=TAMGA (logiciels suivis)\nenabled=1\nautorefresh=1\nbaseurl=dir://{DEPOT}\ntype=rpm-md\ngpgcheck=0\nrepo_gpgcheck=0\npkg_gpgcheck=0\nkeeppackages=0\n"),
        ),
        Manager::Pacman => ("/etc/pacman.conf", format!("\n{PACMAN_BEGIN}\n[{REPO}]\nSigLevel = Optional TrustAll\nServer = file://{DEPOT}\n{PACMAN_END}\n")),
    }
}

/// Architecture au sens de Debian.
fn deb_arch(machine: &str) -> &str {
    match machine {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "armv7" | "armhf" => "armhf",
        "i686" | "i386" => "i386",
        "ppc64le" => "ppc64el",
        other => other,
    }
}

/// Dépôt APT de l'éditeur (format deb822, avec sa clé).
pub fn native_apt_source(id: &str, base: &str, suite: &str, component: &str, machine: &str) -> String {
    let mut s = format!("# TAMGA : dépôt de l'éditeur pour « {id} » (logiciel suivi confié au système).\nTypes: deb\nURIs: {base}\nSuites: {suite}\n");
    if !suite.ends_with('/') && !component.trim().is_empty() {
        s.push_str(&format!("Components: {}\n", component.trim()));
    }
    s.push_str(&format!("Architectures: {}\nSigned-By: /etc/apt/keyrings/tamga-{id}.gpg\n", deb_arch(machine)));
    s
}

/// Fichier .repo du dépôt RPM de l'éditeur. `pkg_signed` : les paquets sont signés ; `repo_signed` :
/// la liste des paquets (repomd.xml) est signée.
pub fn native_rpm_repo(id: &str, base: &str, m: Manager, pkg_signed: bool, repo_signed: bool, keys: usize) -> String {
    let b = |x: bool| if x { "1" } else { "0" };
    let gpgkey: Vec<String> = (1..=keys.max(1)).map(|i| format!("file:///etc/pki/rpm-gpg/RPM-GPG-KEY-tamga-{id}-{i}")).collect();
    let mut s = format!("# TAMGA : dépôt de l'éditeur pour « {id} » (logiciel suivi confié au système).\n[tamga-{id}]\nname={id} (TAMGA)\nbaseurl={base}\nenabled=1\n");
    match m {
        Manager::Zypper => s.push_str(&format!(
            "autorefresh=1\ntype=rpm-md\ngpgcheck={}\nrepo_gpgcheck={}\npkg_gpgcheck={}\n",
            b(pkg_signed || repo_signed),
            b(repo_signed),
            b(pkg_signed)
        )),
        _ => s.push_str(&format!("gpgcheck={}\nrepo_gpgcheck={}\n", b(pkg_signed), b(repo_signed))),
    }
    s.push_str(&format!("gpgkey={}\n", gpgkey.join(" ")));
    s
}

/// Fichiers où le système déclare ses dépôts.
fn repo_files(m: Manager, root: &Path) -> Vec<PathBuf> {
    let list = |dir: &str, exts: &[&str]| -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(root.join(dir.trim_start_matches('/')))
            .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|x| x.to_str()).is_some_and(|x| exts.contains(&x))).collect())
            .unwrap_or_default();
        v.sort();
        v
    };
    match m {
        Manager::Apt => {
            let mut v = vec![root.join("etc/apt/sources.list")];
            v.extend(list("/etc/apt/sources.list.d", &["list", "sources"]));
            v
        }
        Manager::Dnf => list("/etc/yum.repos.d", &["repo"]),
        Manager::Zypper => list("/etc/zypp/repos.d", &["repo"]),
        Manager::Pacman => Vec::new(),
    }
}

/// Le dépôt de l'éditeur est-il déjà déclaré au système (à la main, ou par son paquet) ? Ajouter une
/// seconde déclaration avec une autre clé ferait échouer apt (« Conflicting values set for option
/// Signed-By »). Les fichiers de TAMGA eux-mêmes ne comptent pas.
pub fn configured_in(base: &str, m: Manager, root: &Path) -> Option<PathBuf> {
    let want = base.trim().trim_end_matches('/').to_lowercase();
    if want.is_empty() {
        return None;
    }
    for f in repo_files(m, root) {
        if f.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("tamga")) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let found = text.lines().map(str::trim).filter(|l| !l.starts_with('#')).any(|l| {
            l.split(|c: char| c.is_whitespace() || c == '=' || c == '[' || c == ']')
                .any(|tok| tok.trim_end_matches('/').to_lowercase() == want)
        });
        if found {
            return Some(f);
        }
    }
    None
}

/* ------------------------------------------------------------------ scripts lancés en administrateur */

/// Ce que le script de « Confier au système » doit faire.
#[derive(Clone, Debug)]
pub enum Kind {
    /// Le dépôt de l'éditeur est déjà déclaré au système : seulement la fiche.
    Existing,
    /// Dépôt APT de l'éditeur : clé (cle.gpg) et déclaration (depot.sources), puis vérification.
    NativeApt { package: String, base: String },
    /// Dépôt RPM de l'éditeur : clés (cle-1.asc…) importées dans rpm, déclaration (depot.repo).
    NativeRpm { package: String, keys: usize },
    /// Dépôt local : utilisateur, dossiers, programme, déclaration, service et minuteur.
    Local { engine: Engine },
}

const SCRIPT_HEAD: &str = "#!/bin/sh\n# Script écrit par TAMGA et lancé avec les droits d'administrateur.\n# Written by TAMGA, run with administrator rights.\nset -e\nD=$(cd \"$(dirname \"$0\")\" && pwd)\n";

/// Liste des clés connues de rpm, une par ligne (« k:<clé> » avec rpmkeys --list, rpm 4.19 et plus ;
/// sinon « p:gpg-pubkey-… »), pour savoir lesquelles TAMGA a ajoutées et les retirer ensuite.
const RPM_KEYS_FN: &str = "cles_rpm() {\n  if rpmkeys --list >/dev/null 2>&1; then rpmkeys --list 2>/dev/null | awk 'NF {print \"k:\" $1}'\n  else rpm -q gpg-pubkey --qf '%{NAME}-%{VERSION}-%{RELEASE}\\n' 2>/dev/null | grep '^gpg-pubkey-' | sed 's/^/p:/' || true\n  fi\n}\n";

/// Script de « Confier au système ». Les fichiers à poser sont à côté du script (entree.json, cle.key,
/// cle.gpg, cle-N.asc, depot.sources / depot.repo, depot/…, tamga-depot.service, tamga-depot.timer, depot.conf).
pub fn handover_script(id: &str, m: Manager, kind: &Kind) -> String {
    let conf = format!("{CONF_DIR}/{id}");
    let mut s = String::from(SCRIPT_HEAD);
    s.push_str(&format!("# Confier « {id} » au gestionnaire de mises à jour du système ({}).\n", m.name()));
    s.push_str(&format!("install -d -m 755 /etc/tamga {CONF_DIR}\n"));
    match kind {
        Kind::Existing => {}
        Kind::NativeApt { package, base } => {
            let src = format!("/etc/apt/sources.list.d/tamga-{id}.sources");
            let key = format!("/etc/apt/keyrings/tamga-{id}.gpg");
            s.push_str(&format!("install -d -m 755 /etc/apt/keyrings\ninstall -m 644 \"$D/cle.gpg\" {key}\ninstall -m 644 \"$D/depot.sources\" {src}\n"));
            s.push_str("echo \"TAMGA: apt-get update\"\napt-get update -q || true\n");
            s.push_str(&format!(
                "if ! apt-cache policy {} 2>/dev/null | grep -qF {}; then\n  rm -f {src} {key}\n  echo \"TAMGA: le dépôt n'a pas été accepté par apt / the repository was not accepted by apt\" >&2\n  exit {CHECK_FAILED}\nfi\n",
                sq(package),
                sq(base.trim_end_matches('/'))
            ));
        }
        Kind::NativeRpm { package, keys } => {
            let repo = match m {
                Manager::Zypper => format!("/etc/zypp/repos.d/tamga-{id}.repo"),
                _ => format!("/etc/yum.repos.d/tamga-{id}.repo"),
            };
            s.push_str(RPM_KEYS_FN);
            s.push_str("install -d -m 755 /etc/pki/rpm-gpg\nAVANT=$(cles_rpm)\n");
            for i in 1..=*keys {
                let k = format!("/etc/pki/rpm-gpg/RPM-GPG-KEY-tamga-{id}-{i}");
                s.push_str(&format!("install -m 644 \"$D/cle-{i}.asc\" {k}\nrpm --import {k}\n"));
            }
            s.push_str(&format!("APRES=$(cles_rpm)\nprintf '%s\\n' \"$APRES\" | grep -vxF -e \"$AVANT\" | sed '/^$/d' > {conf}.cles-rpm || true\n"));
            s.push_str(&format!("install -m 644 \"$D/depot.repo\" {repo}\n"));
            let check = match m {
                Manager::Zypper => format!(
                    "zypper --non-interactive refresh tamga-{id} && zypper --non-interactive search --repo tamga-{id} --match-exact {} >/dev/null",
                    sq(package)
                ),
                _ => format!("dnf -y -q makecache --repo=tamga-{id} && dnf -y -q repoquery --repo=tamga-{id} {} 2>/dev/null | grep -q .", sq(package)),
            };
            s.push_str(&format!("echo \"TAMGA: {}\"\n", if m == Manager::Zypper { "zypper refresh" } else { "dnf makecache" }));
            s.push_str(&format!(
                "if ! {{ {check}; }}; then\n  rm -f {repo} /etc/pki/rpm-gpg/RPM-GPG-KEY-tamga-{id}-*\n  while read -r c; do case \"$c\" in k:*) rpmkeys --delete \"${{c#k:}}\" >/dev/null 2>&1 || true ;; p:*) rpm -e \"${{c#p:}}\" >/dev/null 2>&1 || true ;; esac; done < {conf}.cles-rpm\n  rm -f {conf}.cles-rpm\n  echo \"TAMGA: le dépôt n'a pas été accepté par {} / the repository was not accepted\" >&2\n  exit {CHECK_FAILED}\nfi\n",
                m.name()
            ));
        }
        Kind::Local { engine } => {
            s.push_str(&format!(
                "if ! getent passwd {USER} >/dev/null 2>&1; then\n  NL=$(command -v nologin || echo /bin/false)\n  useradd --system --user-group --home-dir {HOME} --no-create-home --shell \"$NL\" --comment 'TAMGA depot local' {USER}\nfi\n"
            ));
            s.push_str(&format!("install -d -m 755 -o {USER} -g {USER} {HOME} {DEPOT}\n"));
            s.push_str(&format!(
                "if [ ! -e {DEPOT}/{idx} ]; then cp -R \"$D/depot/.\" {DEPOT}/; fi\nchown -R {USER}:{USER} {DEPOT}\nchmod -R a+rX {DEPOT}\n",
                idx = m.index_file()
            ));
            if let Some(from) = &engine.copy_from {
                s.push_str(&format!("install -d -m 755 {ENGINE_DIR}\ninstall -m 755 {} {}\n", sq(&from.to_string_lossy()), sq(&engine.path)));
            }
            let (path, _) = local_repo_config(m);
            if m == Manager::Pacman {
                s.push_str(&format!("if ! grep -qxF '[{REPO}]' {path}; then cat \"$D/depot.conf\" >> {path}; fi\n"));
            } else {
                s.push_str(&format!("install -d -m 755 {}\ninstall -m 644 \"$D/depot.conf\" {path}\n", Path::new(path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()));
            }
            s.push_str(&format!(
                "install -m 644 \"$D/{UNIT}.service\" /etc/systemd/system/{UNIT}.service\ninstall -m 644 \"$D/{UNIT}.timer\" /etc/systemd/system/{UNIT}.timer\n"
            ));
            // SELinux : les fichiers posés prennent le type prévu pour leur place (programme, données…).
            s.push_str(&format!(
                "if command -v restorecon >/dev/null 2>&1; then restorecon -R {HOME} /etc/systemd/system/{UNIT}.service /etc/systemd/system/{UNIT}.timer {} 2>/dev/null || true; fi\nsystemctl daemon-reload\nsystemctl enable --now {UNIT}.timer\n",
                if engine.copy_from.is_some() { ENGINE_DIR } else { "" }
            ));
        }
    }
    // La fiche en dernier : le service ne voit le logiciel qu'une fois tout en place.
    s.push_str(&format!("install -m 644 \"$D/entree.json\" {conf}.json\nif [ -f \"$D/cle.key\" ]; then install -m 644 \"$D/cle.key\" {conf}.key; fi\n"));
    if matches!(kind, Kind::Local { .. }) {
        // Première préparation du dépôt tout de suite (le minuteur prend ensuite le relais).
        s.push_str(&format!(
            "echo \"TAMGA: {UNIT}\"\nT0=$(date +%s)\nsystemctl start {UNIT}.service || echo \"TAMGA: le dépôt n'a pas pu être préparé maintenant / the repository could not be prepared now\" >&2\njournalctl -u {UNIT}.service --since \"@$T0\" --no-pager -o cat 2>/dev/null | tail -n 40 || true\n"
        ));
    }
    s
}

/// Script de « Reprendre » : enlève ce que TAMGA a ajouté pour ce logiciel ; s'il ne reste plus de
/// logiciel dans le dépôt local, enlève aussi le dépôt, le service, son utilisateur et la copie de TAMGA.
pub fn takeback_script(id: &str) -> String {
    let conf = format!("{CONF_DIR}/{id}");
    let mut s = String::from(SCRIPT_HEAD);
    s.push_str(&format!("# Reprendre « {id} » : TAMGA enlève ce qu'il a ajouté au système. Le logiciel reste installé.\n"));
    s.push_str(&format!(
        "rm -f /etc/apt/sources.list.d/tamga-{id}.sources /etc/apt/keyrings/tamga-{id}.gpg /etc/yum.repos.d/tamga-{id}.repo /etc/zypp/repos.d/tamga-{id}.repo /etc/pki/rpm-gpg/RPM-GPG-KEY-tamga-{id}-*\n"
    ));
    s.push_str(&format!(
        "if [ -s {conf}.cles-rpm ]; then\n  while read -r c; do case \"$c\" in k:*) rpmkeys --delete \"${{c#k:}}\" >/dev/null 2>&1 || true ;; p:*) rpm -e \"${{c#p:}}\" >/dev/null 2>&1 || true ;; esac; done < {conf}.cles-rpm\nfi\n"
    ));
    s.push_str(&format!("rm -f {conf}.json {conf}.key {conf}.cles-rpm\n"));
    s.push_str(&format!(
        "if grep -qs '\"mode\": \"local\"' {CONF_DIR}/*.json; then\n  # D'autres logiciels restent dans le dépôt local : il est refait sans celui-ci.\n  systemctl start --no-block {UNIT}.service 2>/dev/null || true\nelse\n  systemctl disable --now {UNIT}.timer >/dev/null 2>&1 || true\n  systemctl stop {UNIT}.service >/dev/null 2>&1 || true\n  rm -f /etc/systemd/system/{UNIT}.service /etc/systemd/system/{UNIT}.timer\n  systemctl daemon-reload >/dev/null 2>&1 || true\n  rm -f /etc/apt/sources.list.d/tamga.sources /etc/yum.repos.d/tamga.repo /etc/zypp/repos.d/tamga.repo\n  if [ -f /etc/pacman.conf ]; then sed -i '/^# TAMGA-DEBUT/,/^# TAMGA-FIN/d' /etc/pacman.conf; rm -f /var/lib/pacman/sync/{REPO}.db; fi\n  rm -rf /var/cache/zypp/raw/{REPO} /var/cache/zypp/solv/{REPO} /var/cache/zypp/packages/{REPO}\n  rm -rf {HOME} /var/cache/tamga {ENGINE_DIR}\n  if getent passwd {USER} >/dev/null 2>&1; then userdel {USER} >/dev/null 2>&1 || true; fi\n  if getent group {USER} >/dev/null 2>&1; then groupdel {USER} >/dev/null 2>&1 || true; fi\nfi\n"
    ));
    s.push_str(&format!("rmdir {CONF_DIR} /etc/tamga 2>/dev/null || true\n"));
    s
}

/* ------------------------------------------------------------------ confier, reprendre */

/// Lance un script (avec pkexec ou sudo si besoin). Retourne le code de sortie.
fn run_script(script: &Path, elevation: crate::install::Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<i32> {
    let mut argv: Vec<String> = vec!["sh".into(), script.to_string_lossy().into_owned()];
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
    let plan = crate::install::InstallPlan { display: argv.join(" "), argv };
    crate::install::run(&plan, on_line)
}

fn write(dir: &Path, name: &str, data: impl AsRef<[u8]>) -> Result<()> {
    std::fs::write(dir.join(name), data).with_context(|| name.to_string())
}

/// Confie un logiciel suivi au gestionnaire de mises à jour du système. Retourne le mode choisi.
/// `on_line` reçoit ce qu'affichent les commandes lancées (apt-get update, dnf…).
pub fn handover(net: &Net, f: &Followed, sys: &SystemInfo, elevation: crate::install::Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<Mode> {
    let Some(m) = Manager::detect(sys) else { bail!("err.sys_unsupported") };
    // Code source : il faut le fabriquer, ce que le service du dépôt local (sans droits) ne fait pas.
    if matches!(f.source, Source::Code { .. }) {
        bail!("err.sys_code_source");
    }
    let mut mode = mode_for(f, m);
    let stage = tempfile::Builder::new().prefix("tamga-systeme-").tempdir()?;
    let dir = stage.path();
    let ring = follow::keyring_of(f)?;
    if ring.is_some() {
        std::fs::copy(follow::key_file(&f.id), dir.join("cle.key")).context("err.follow_key_missing")?;
    }
    let mut existing = None;
    let mut kind = None;
    if mode == Mode::Native {
        let ring = ring.as_ref().context("err.follow_key_missing")?;
        match &f.source {
            Source::Apt { base, suite, component, package } => {
                if let Some(p) = configured_in(base, m, Path::new("/")) {
                    existing = Some(p.to_string_lossy().into_owned());
                    kind = Some(Kind::Existing);
                } else {
                    write(dir, "cle.gpg", ring.to_binary()?)?;
                    write(dir, "depot.sources", native_apt_source(&f.id, base.trim_end_matches('/'), suite, component, &sys.arch))?;
                    kind = Some(Kind::NativeApt { package: package.clone(), base: base.clone() });
                }
            }
            Source::Rpm { base, package } => {
                if let Some(p) = configured_in(base, m, Path::new("/")) {
                    existing = Some(p.to_string_lossy().into_owned());
                    kind = Some(Kind::Existing);
                } else {
                    let base = base.trim_end_matches('/');
                    let repo_signed = net.try_get(&format!("{base}/repodata/repomd.xml.asc"))?.is_some();
                    let latest = match &f.latest {
                        Some(r) => r.clone(),
                        None => follow::latest(net, f, sys)?,
                    };
                    let info = crate::rpm::read_signature(&mut net.open(&latest.url)?, ring)?;
                    if info.signed || repo_signed {
                        let keys = ring.to_armored_each()?;
                        for (i, k) in keys.iter().enumerate() {
                            write(dir, &format!("cle-{}.asc", i + 1), k)?;
                        }
                        write(dir, "depot.repo", native_rpm_repo(&f.id, base, m, info.signed, repo_signed, keys.len()))?;
                        kind = Some(Kind::NativeRpm { package: package.clone(), keys: keys.len() });
                    } else {
                        // Ni la liste ni les paquets ne sont signés : le gestionnaire ne pourrait rien
                        // vérifier lui-même. TAMGA garde la main (dépôt local, avec ses vérifications).
                        mode = Mode::Local;
                    }
                }
            }
            _ => mode = Mode::Local,
        }
    }
    if mode == Mode::Local {
        if !has_systemd() {
            bail!("err.sys_no_systemd");
        }
        if which("useradd").is_none() {
            bail!("err.sys_unsupported");
        }
        let e = engine()?;
        write(dir, &format!("{UNIT}.service"), service_unit(&e))?;
        write(dir, &format!("{UNIT}.timer"), timer_unit())?;
        write(dir, "depot.conf", local_repo_config(m).1)?;
        let depot = dir.join("depot");
        std::fs::create_dir_all(&depot)?;
        write_index(m, &depot)?;
        kind = Some(Kind::Local { engine: e });
    }
    let kind = kind.context("err.sys_unsupported")?;
    let entry = Entry { id: f.id.clone(), source: f.source.clone(), key: f.key, mode, existing };
    write(dir, "entree.json", serde_json::to_vec_pretty(&entry)?)?;
    let script = dir.join("appliquer.sh");
    write(dir, "appliquer.sh", handover_script(&f.id, m, &kind))?;
    // Le script est lu par l'administrateur depuis ce dossier temporaire.
    set_mode(dir, 0o755)?;
    let code = run_script(&script, elevation, on_line)?;
    match code {
        0 => Ok(mode),
        CHECK_FAILED => bail!("err.sys_check_failed"),
        c => bail!("err.sys_failed: {c}"),
    }
}

/// Reprend un logiciel confié au système : TAMGA enlève ce qu'il avait ajouté.
pub fn take_back(id: &str, elevation: crate::install::Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    let stage = tempfile::Builder::new().prefix("tamga-systeme-").tempdir()?;
    let script = stage.path().join("reprendre.sh");
    std::fs::write(&script, takeback_script(id))?;
    set_mode(stage.path(), 0o755)?;
    let code = run_script(&script, elevation, on_line)?;
    if code != 0 {
        bail!("err.sys_failed: {code}");
    }
    Ok(())
}

/* ------------------------------------------------------------------ le dépôt local (service) */

/// Le service : vérifie chaque logiciel confié en mode local, range ses nouvelles versions dans le
/// dépôt (téléchargées, vérifiées, converties pour ce système), retire ce qui n'y a plus sa place et
/// refait la liste des paquets. Lancé par tamga-depot.service, sous l'utilisateur tamga-depot.
pub fn refresh(net: &Net, sys: &SystemInfo, log: &dyn Fn(&str)) -> Result<DepotState> {
    let me = std::process::Command::new("id").arg("-un").output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    if me != USER {
        bail!("err.sys_depot_user");
    }
    let Some(m) = Manager::detect(sys) else { bail!("err.sys_unsupported") };
    // Les clés des éditeurs sont à côté des fiches.
    follow::use_key_dir(PathBuf::from(CONF_DIR));
    refresh_in(net, sys, m, Path::new(CONF_DIR), Path::new(DEPOT), Path::new(STATE), log)
}

fn refresh_in(net: &Net, sys: &SystemInfo, m: Manager, conf: &Path, depot: &Path, state_path: &Path, log: &dyn Fn(&str)) -> Result<DepotState> {
    std::fs::create_dir_all(depot)?;
    let local: Vec<Entry> = entries_in(conf).into_iter().filter(|e| e.mode == Mode::Local).collect();
    let mut st: DepotState = std::fs::read(state_path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    // Logiciels repris : leurs fichiers quittent le dépôt.
    st.items.retain(|it| {
        let keep = local.iter().any(|e| e.id == it.id);
        if !keep {
            log(&format!("{} : retiré du dépôt / removed from the repository", it.id));
            for f in &it.files {
                let _ = std::fs::remove_file(depot.join(f));
            }
        }
        keep
    });
    for e in &local {
        if !st.items.iter().any(|it| it.id == e.id) {
            st.items.push(DepotItem { id: e.id.clone(), ..Default::default() });
        }
        let it = st.items.iter_mut().find(|it| it.id == e.id).unwrap();
        let mut f = Followed {
            id: e.id.clone(),
            source: e.source.clone(),
            key: e.key,
            installed: it.version.clone(),
            installed_mark: it.mark.clone(),
            latest: None,
            checked: None,
            error: None,
            system: None,
        };
        let newer = follow::check(net, &mut f, sys);
        it.checked = f.checked;
        it.latest = f.latest.clone();
        if let Some(err) = &f.error {
            log(&format!("{} : {err}", e.id));
            it.error = Some(err.clone());
            continue;
        }
        let missing = it.files.is_empty() || it.files.iter().any(|x| !depot.join(x).is_file());
        if !newer && !missing {
            log(&format!("{} : à jour / up to date ({})", e.id, it.version.clone().unwrap_or_default()));
            it.error = None;
            continue;
        }
        match build_one(net, &f, sys, m, depot) {
            Ok((version, files)) => {
                for old in it.files.iter().filter(|x| !files.contains(x)) {
                    let _ = std::fs::remove_file(depot.join(old));
                }
                log(&format!("{} : {} rangé dans le dépôt / added to the repository ({})", e.id, version, files.join(", ")));
                it.files = files;
                it.version = Some(version);
                it.mark = f.latest.as_ref().and_then(|r| r.mark.clone());
                it.error = None;
            }
            Err(err) => {
                let err = format!("{err:#}");
                log(&format!("{} : {err}", e.id));
                it.error = Some(err);
            }
        }
    }
    // Fichiers que plus aucun logiciel ne réclame (restes d'une version précédente).
    let wanted: Vec<&String> = st.items.iter().flat_map(|it| it.files.iter()).collect();
    for name in package_files(m, depot) {
        if !wanted.contains(&&name) {
            let _ = std::fs::remove_file(depot.join(&name));
        }
    }
    write_index(m, depot)?;
    st.updated = Some(follow::now());
    let tmp = state_path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(&st)?)?;
    std::fs::rename(&tmp, state_path)?;
    Ok(st)
}

/// Télécharge, vérifie et convertit la dernière version ; la range dans le dépôt. Retourne la version
/// et les noms des fichiers rangés.
fn build_one(net: &Net, f: &Followed, sys: &SystemInfo, m: Manager, depot: &Path) -> Result<(String, Vec<String>)> {
    let r = f.latest.clone().context("err.follow_no_release")?;
    let (file, _guarantee) = follow::fetch(net, f, &r, &|_, _| {})?;
    let g = crate::multi::gather(std::slice::from_ref(&file), sys)?;
    if g.target != Some(m.format()) {
        bail!("err.install_not_here");
    }
    if g.items.is_empty() {
        bail!("err.multi_none");
    }
    let version = if r.version.is_empty() { g.items[0].version.clone() } else { r.version.clone() };
    let made = crate::multi::prepare(&g, sys, &|_, _| {})?;
    let mut names = Vec::new();
    for p in made {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).context("nom de fichier")?;
        // Deux logiciels suivis par de simples liens peuvent avoir le même nom de fichier (« latest.deb ») :
        // le nom du logiciel suivi le précède.
        let name = if name.starts_with(&f.id) { name } else { format!("{}-{name}", f.id) };
        let part = depot.join(format!(".{name}.part"));
        std::fs::copy(&p, &part)?;
        set_mode(&part, 0o644)?;
        std::fs::rename(&part, depot.join(&name))?;
        names.push(name);
    }
    let _ = std::fs::remove_file(&file);
    Ok((version, names))
}

/* ------------------------------------------------------------------ listes des paquets du dépôt */

/// Paquets du dépôt (noms de fichiers, triés).
fn package_files(m: Manager, dir: &Path) -> Vec<String> {
    let ok = |n: &str| match m {
        Manager::Apt => n.ends_with(".deb"),
        Manager::Dnf | Manager::Zypper => n.ends_with(".rpm"),
        Manager::Pacman => n.contains(".pkg.tar"),
    };
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.') && ok(n)).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Refait la liste des paquets du dépôt, dans le format de ce gestionnaire.
pub fn write_index(m: Manager, dir: &Path) -> Result<()> {
    match m {
        Manager::Apt => deb_index(dir),
        Manager::Dnf | Manager::Zypper => rpm_index(dir),
        Manager::Pacman => arch_index(dir),
    }
}

/// Écrit un fichier d'un coup (fichier temporaire puis renommage), lisible par tous.
fn put(path: &Path, data: &[u8]) -> Result<()> {
    let tmp = path.with_file_name(format!(".{}.tmp", path.file_name().unwrap().to_string_lossy()));
    std::fs::write(&tmp, data)?;
    set_mode(&tmp, 0o644)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn gzip(data: &[u8]) -> Result<Vec<u8>> {
    let mut e = flate2::GzBuilder::new().mtime(0).write(Vec::new(), flate2::Compression::best());
    e.write_all(data)?;
    Ok(e.finish()?)
}

fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// SHA-256, MD5 et taille d'un fichier.
fn file_hashes(p: &Path) -> Result<(String, String, u64)> {
    use md5::Md5;
    let mut f = std::fs::File::open(p)?;
    let (mut a, mut b, mut n) = (Sha256::new(), Md5::new(), 0u64);
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let k = f.read(&mut buf)?;
        if k == 0 {
            break;
        }
        a.update(&buf[..k]);
        b.update(&buf[..k]);
        n += k as u64;
    }
    Ok((hex::encode(a.finalize()), hex::encode(b.finalize()), n))
}

/// Dépôt APT « plat » : Packages, Packages.gz et Release (sans signature : le dépôt est déclaré
/// « Trusted: yes », il est sur cet ordinateur et seul le service peut y écrire).
fn deb_index(dir: &Path) -> Result<()> {
    let mut packages = String::new();
    for name in package_files(Manager::Apt, dir) {
        let p = dir.join(&name);
        let fields = crate::deb::read_control(&p).with_context(|| name.clone())?;
        let (sha256, md5, size) = file_hashes(&p)?;
        for (k, v) in &fields {
            if ["Filename", "Size", "MD5sum", "SHA1", "SHA256", "SHA512"].iter().any(|x| x.eq_ignore_ascii_case(k)) {
                continue;
            }
            packages.push_str(&format!("{k}: {v}\n"));
        }
        packages.push_str(&format!("Filename: ./{name}\nSize: {size}\nMD5sum: {md5}\nSHA256: {sha256}\n\n"));
    }
    let gz = gzip(packages.as_bytes())?;
    put(&dir.join("Packages"), packages.as_bytes())?;
    put(&dir.join("Packages.gz"), &gz)?;
    let md5 = |d: &[u8]| {
        use md5::{Digest as _, Md5};
        hex::encode(Md5::digest(d))
    };
    let release = format!(
        "Origin: TAMGA\nLabel: TAMGA\nDescription: TAMGA - logiciels suivis / followed software\nDate: {}\nMD5Sum:\n {} {} Packages\n {} {} Packages.gz\nSHA256:\n {} {} Packages\n {} {} Packages.gz\n",
        crate::polish::rfc2822(follow::now()).replace("+0000", "UTC"),
        md5(packages.as_bytes()),
        packages.len(),
        md5(&gz),
        gz.len(),
        sha256_hex(packages.as_bytes()),
        packages.len(),
        sha256_hex(&gz),
        gz.len()
    );
    put(&dir.join("Release"), release.as_bytes())
}

fn xml(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .map(|c| match c {
            '&' => "&amp;".to_string(),
            '<' => "&lt;".to_string(),
            '>' => "&gt;".to_string(),
            '"' => "&quot;".to_string(),
            c => c.to_string(),
        })
        .collect()
}

/// « 1:2.3-4 » → (« 1 », « 2.3 », Some(« 4 »)).
fn split_evr(s: &str) -> (String, String, Option<String>) {
    let (e, rest) = match s.split_once(':') {
        Some((e, r)) if !e.is_empty() && e.chars().all(|c| c.is_ascii_digit()) => (e.to_string(), r),
        _ => ("0".to_string(), s),
    };
    match rest.rsplit_once('-') {
        Some((v, r)) => (e, v.to_string(), Some(r.to_string())),
        None => (e, rest.to_string(), None),
    }
}

/// Entrées <rpm:entry> d'une liste de dépendances (requires, provides…).
fn rpm_entries(h: &crate::rpm::Header, names: u32, flags: u32, versions: u32, requires: bool) -> String {
    use crate::rpm::Value;
    let strs = |t: u32| h.get(&t).map(|v: &Value| v.as_strs()).unwrap_or_default();
    let n = strs(names);
    let v = strs(versions);
    let f: Vec<i64> = h.get(&flags).map(|x| x.as_ints()).unwrap_or_default();
    let mut seen = std::collections::BTreeSet::new();
    let mut out = String::new();
    for (i, name) in n.iter().enumerate() {
        let fl = f.get(i).copied().unwrap_or(0) as u32;
        if requires && (name.starts_with("rpmlib(") || fl & (1 << 24) != 0) {
            continue;
        }
        let ver = v.get(i).cloned().unwrap_or_default();
        if !seen.insert((name.clone(), fl & 0xf, ver.clone())) {
            continue;
        }
        let mut e = format!("<rpm:entry name=\"{}\"", xml(name));
        let op = match fl & 0xf {
            2 => Some("LT"),
            4 => Some("GT"),
            8 => Some("EQ"),
            10 => Some("LE"),
            12 => Some("GE"),
            _ => None,
        };
        if let (Some(op), false) = (op, ver.is_empty()) {
            let (ep, vv, rel) = split_evr(&ver);
            e.push_str(&format!(" flags=\"{op}\" epoch=\"{}\" ver=\"{}\"", xml(&ep), xml(&vv)));
            if let Some(r) = rel {
                e.push_str(&format!(" rel=\"{}\"", xml(&r)));
            }
        }
        if requires && fl & (64 | 512 | 1024) != 0 {
            e.push_str(" pre=\"1\"");
        }
        e.push_str("/>");
        out.push_str(&e);
        out.push('\n');
    }
    out
}

/// Ce que dit un .rpm pour les listes du dépôt.
struct RpmEntry {
    name: String,
    arch: String,
    epoch: String,
    version: String,
    release: String,
    pkgid: String,
    primary: String,
    files: Vec<(String, bool)>,
}

fn read_rpm_entry(dir: &Path, file: &str) -> Result<RpmEntry> {
    use crate::rpm::{read_header, tag, Value};
    let p = dir.join(file);
    let (pkgid, _, size) = file_hashes(&p)?;
    let mut r = std::io::BufReader::new(std::fs::File::open(&p)?);
    let mut lead = [0u8; 96];
    r.read_exact(&mut lead)?;
    if lead[0..4] != [0xed, 0xab, 0xee, 0xdb] {
        bail!("{file} : ce n'est pas un paquet .rpm");
    }
    let (sig, sig_raw) = read_header(&mut r)?;
    let pad = (8 - sig_raw.len() % 8) % 8;
    let mut padbuf = vec![0u8; pad];
    r.read_exact(&mut padbuf)?;
    let (h, main_raw) = read_header(&mut r)?;
    let start = 96 + sig_raw.len() + pad;
    let end = start + main_raw.len();
    let s = |t: u32| h.get(&t).and_then(|v: &Value| v.as_str()).unwrap_or("").to_string();
    let i = |t: u32| h.get(&t).and_then(|v| v.as_ints().first().copied());
    let name = s(tag::NAME);
    let arch = if h.contains_key(&1044) { s(tag::ARCH) } else { "src".into() };
    let epoch = i(tag::EPOCH).map(|e| e.to_string()).unwrap_or_else(|| "0".into());
    let (version, release) = (s(tag::VERSION), s(tag::RELEASE));
    let archive = i(1046).or_else(|| sig.get(&1007).and_then(|v| v.as_ints().first().copied())).unwrap_or(0);
    let mtime = std::fs::metadata(&p).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    // Fichiers : noms en trois parties (dossiers, noms, index), ou ancienne liste complète.
    let strs = |t: u32| h.get(&t).map(|v| v.as_strs()).unwrap_or_default();
    let ints = |t: u32| h.get(&t).map(|v| v.as_ints()).unwrap_or_default();
    let mut paths: Vec<String> = Vec::new();
    let (bases, dirs, idx) = (strs(tag::BASENAMES), strs(tag::DIRNAMES), ints(tag::DIRINDEXES));
    if !bases.is_empty() {
        for (k, b) in bases.iter().enumerate() {
            let d = idx.get(k).and_then(|x| dirs.get(*x as usize)).cloned().unwrap_or_default();
            paths.push(format!("{d}{b}"));
        }
    } else {
        paths = strs(1027);
    }
    let modes = ints(tag::FILEMODES);
    let fflags = ints(tag::FILEFLAGS);
    let files: Vec<(String, bool, bool)> = paths
        .iter()
        .enumerate()
        .map(|(k, p)| {
            let mode = modes.get(k).copied().unwrap_or(0) as u32 & 0xffff;
            let ghost = fflags.get(k).copied().unwrap_or(0) as u32 & (1 << 6) != 0;
            (p.clone(), mode & 0o170000 == 0o040000, ghost)
        })
        .collect();
    let file_xml = |(p, dir, ghost): &(String, bool, bool)| {
        let ty = if *dir { " type=\"dir\"" } else if *ghost { " type=\"ghost\"" } else { "" };
        format!("<file{ty}>{}</file>\n", xml(p))
    };
    let primary_files: String = files.iter().filter(|(p, _, _)| p.starts_with("/etc/") || p.contains("bin/") || p == "/usr/lib/sendmail").map(file_xml).collect();
    let rel_attr = format!("rel=\"{}\"", xml(&release));
    let mut x = String::new();
    x.push_str("<package type=\"rpm\">\n");
    x.push_str(&format!("<name>{}</name>\n<arch>{}</arch>\n", xml(&name), xml(&arch)));
    x.push_str(&format!("<version epoch=\"{}\" ver=\"{}\" {rel_attr}/>\n", xml(&epoch), xml(&version)));
    x.push_str(&format!("<checksum type=\"sha256\" pkgid=\"YES\">{pkgid}</checksum>\n"));
    x.push_str(&format!("<summary>{}</summary>\n<description>{}</description>\n", xml(&s(tag::SUMMARY)), xml(&s(tag::DESCRIPTION))));
    x.push_str(&format!("<packager>{}</packager>\n<url>{}</url>\n", xml(&s(tag::PACKAGER)), xml(&s(tag::URL))));
    x.push_str(&format!("<time file=\"{mtime}\" build=\"{}\"/>\n", i(tag::BUILDTIME).unwrap_or(0)));
    x.push_str(&format!("<size package=\"{size}\" installed=\"{}\" archive=\"{archive}\"/>\n", i(tag::SIZE).unwrap_or(0)));
    x.push_str(&format!("<location href=\"{}\"/>\n", xml(file)));
    x.push_str("<format>\n");
    x.push_str(&format!("<rpm:license>{}</rpm:license>\n<rpm:vendor>{}</rpm:vendor>\n", xml(&s(tag::LICENSE)), xml(&s(tag::VENDOR))));
    x.push_str(&format!("<rpm:group>{}</rpm:group>\n<rpm:buildhost>{}</rpm:buildhost>\n", xml(&s(tag::GROUP)), xml(&s(tag::BUILDHOST))));
    x.push_str(&format!("<rpm:sourcerpm>{}</rpm:sourcerpm>\n", xml(&s(tag::SOURCERPM))));
    x.push_str(&format!("<rpm:header-range start=\"{start}\" end=\"{end}\"/>\n"));
    for (label, n, f, v, req) in [
        ("provides", tag::PROVIDENAME, tag::PROVIDEFLAGS, tag::PROVIDEVERSION, false),
        ("requires", tag::REQUIRENAME, tag::REQUIREFLAGS, tag::REQUIREVERSION, true),
        ("conflicts", tag::CONFLICTNAME, tag::CONFLICTFLAGS, tag::CONFLICTVERSION, false),
        ("obsoletes", tag::OBSOLETENAME, tag::OBSOLETEFLAGS, tag::OBSOLETEVERSION, false),
    ] {
        let e = rpm_entries(&h, n, f, v, req);
        if !e.is_empty() {
            x.push_str(&format!("<rpm:{label}>\n{e}</rpm:{label}>\n"));
        }
    }
    x.push_str(&primary_files);
    x.push_str("</format>\n</package>\n");
    Ok(RpmEntry { name, arch, epoch, version, release, pkgid, primary: x, files: files.into_iter().map(|(p, d, _)| (p, d)).collect() })
}

/// Dépôt rpm-md : repodata/ (primary, filelists, other) et repomd.xml, écrit en dernier.
fn rpm_index(dir: &Path) -> Result<()> {
    let entries: Vec<RpmEntry> = package_files(Manager::Dnf, dir).iter().map(|f| read_rpm_entry(dir, f)).collect::<Result<_>>()?;
    let n = entries.len();
    let mut primary = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<metadata xmlns=\"http://linux.duke.edu/metadata/common\" xmlns:rpm=\"http://linux.duke.edu/metadata/rpm\" packages=\"{n}\">\n");
    let mut filelists = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<filelists xmlns=\"http://linux.duke.edu/metadata/filelists\" packages=\"{n}\">\n");
    let mut other = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<otherdata xmlns=\"http://linux.duke.edu/metadata/other\" packages=\"{n}\">\n");
    for e in &entries {
        primary.push_str(&e.primary);
        let head = format!(
            "<package pkgid=\"{}\" name=\"{}\" arch=\"{}\">\n<version epoch=\"{}\" ver=\"{}\" rel=\"{}\"/>\n",
            e.pkgid,
            xml(&e.name),
            xml(&e.arch),
            xml(&e.epoch),
            xml(&e.version),
            xml(&e.release)
        );
        filelists.push_str(&head);
        for (p, d) in &e.files {
            filelists.push_str(&format!("<file{}>{}</file>\n", if *d { " type=\"dir\"" } else { "" }, xml(p)));
        }
        filelists.push_str("</package>\n");
        other.push_str(&head);
        other.push_str("</package>\n");
    }
    primary.push_str("</metadata>\n");
    filelists.push_str("</filelists>\n");
    other.push_str("</otherdata>\n");
    let rd = dir.join("repodata");
    std::fs::create_dir_all(&rd)?;
    set_mode(&rd, 0o755)?;
    let now = follow::now();
    let mut repomd = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<repomd xmlns=\"http://linux.duke.edu/metadata/repo\" xmlns:rpm=\"http://linux.duke.edu/metadata/rpm\">\n<revision>{now}</revision>\n");
    let mut keep = Vec::new();
    for (kind, text) in [("primary", &primary), ("filelists", &filelists), ("other", &other)] {
        let gz = gzip(text.as_bytes())?;
        let sum = sha256_hex(&gz);
        let name = format!("{sum}-{kind}.xml.gz");
        put(&rd.join(&name), &gz)?;
        keep.push(name.clone());
        repomd.push_str(&format!(
            "<data type=\"{kind}\">\n<checksum type=\"sha256\">{sum}</checksum>\n<open-checksum type=\"sha256\">{}</open-checksum>\n<location href=\"repodata/{name}\"/>\n<timestamp>{now}</timestamp>\n<size>{}</size>\n<open-size>{}</open-size>\n</data>\n",
            sha256_hex(text.as_bytes()),
            gz.len(),
            text.len()
        ));
    }
    repomd.push_str("</repomd>\n");
    put(&rd.join("repomd.xml"), repomd.as_bytes())?;
    // Les listes précédentes ne servent plus.
    if let Ok(rdir) = std::fs::read_dir(&rd) {
        for e in rdir.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n != "repomd.xml" && !keep.contains(&n) && !n.starts_with('.') {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    Ok(())
}

/// Lit .PKGINFO d'un paquet Arch (sans le reste du contenu).
fn read_pkginfo(p: &Path) -> Result<Vec<(String, String)>> {
    let f = std::fs::File::open(p)?;
    let dec = crate::compress::auto_decoder(std::io::BufReader::new(f))?;
    let mut ar = tar::Archive::new(dec);
    for e in ar.entries()? {
        let mut e = e?;
        if e.path()?.to_string_lossy() == ".PKGINFO" {
            let mut s = String::new();
            e.read_to_string(&mut s)?;
            return Ok(crate::pacman::parse_pkginfo(&s));
        }
    }
    bail!("{} : fichier .PKGINFO manquant", p.display())
}

/// Dépôt pacman : tamga.db (archive tar.gz d'un dossier « nom-version/desc » par paquet).
fn arch_index(dir: &Path) -> Result<()> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    let mut tb = tar::Builder::new(gz);
    let now = follow::now();
    for name in package_files(Manager::Pacman, dir) {
        let p = dir.join(&name);
        let info = read_pkginfo(&p).with_context(|| name.clone())?;
        let all = |k: &str| -> Vec<String> { info.iter().filter(|(x, _)| x == k).map(|(_, v)| v.clone()).collect() };
        let one = |k: &str| all(k).into_iter().next().unwrap_or_default();
        let (sha256, _, size) = file_hashes(&p)?;
        let pkgname = one("pkgname");
        let ver = one("pkgver");
        let mut desc = String::new();
        let mut sec = |k: &str, vals: Vec<String>| {
            let vals: Vec<String> = vals.into_iter().filter(|v| !v.is_empty()).collect();
            if !vals.is_empty() {
                desc.push_str(&format!("%{k}%\n{}\n\n", vals.join("\n")));
            }
        };
        sec("FILENAME", vec![name.clone()]);
        sec("NAME", vec![pkgname.clone()]);
        sec("BASE", vec![if one("pkgbase").is_empty() { pkgname.clone() } else { one("pkgbase") }]);
        sec("VERSION", vec![ver.clone()]);
        sec("DESC", vec![one("pkgdesc")]);
        sec("GROUPS", all("group"));
        sec("CSIZE", vec![size.to_string()]);
        sec("ISIZE", vec![one("size")]);
        sec("SHA256SUM", vec![sha256]);
        sec("URL", vec![one("url")]);
        sec("LICENSE", all("license"));
        sec("ARCH", vec![one("arch")]);
        sec("BUILDDATE", vec![one("builddate")]);
        sec("PACKAGER", vec![one("packager")]);
        sec("REPLACES", all("replaces"));
        sec("CONFLICTS", all("conflict"));
        sec("PROVIDES", all("provides"));
        sec("DEPENDS", all("depend"));
        sec("OPTDEPENDS", all("optdepend"));
        sec("MAKEDEPENDS", all("makedepend"));
        let folder = format!("{pkgname}-{ver}");
        let mut hd = tar::Header::new_gnu();
        hd.set_entry_type(tar::EntryType::Directory);
        hd.set_mode(0o755);
        hd.set_size(0);
        hd.set_mtime(now);
        tb.append_data(&mut hd, format!("{folder}/"), std::io::empty())?;
        let mut hf = tar::Header::new_gnu();
        hf.set_mode(0o644);
        hf.set_size(desc.len() as u64);
        hf.set_mtime(now);
        tb.append_data(&mut hf, format!("{folder}/desc"), desc.as_bytes())?;
    }
    let gz = tb.into_inner()?;
    let data = gz.finish()?;
    put(&dir.join(format!("{REPO}.db")), &data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Dependency, Metadata, Scripts};
    use crate::tree::Tree;

    fn meta(name: &str, version: &str) -> Metadata {
        Metadata {
            name: name.into(),
            version: version.into(),
            release: "1".into(),
            arch: "x86_64".into(),
            summary: "Essai de TAMGA".into(),
            description: "Un paquet pour essayer le dépôt local.\nDeuxième ligne & <caractères>.".into(),
            license: "MIT".into(),
            url: "https://example.org".into(),
            maintainer: "TAMGA <test@tamga.invalid>".into(),
            depends: vec![Dependency::simple("bash")],
            ..Default::default()
        }
    }

    fn tree() -> Tree {
        let mut t = Tree::new().unwrap();
        t.add_file_bytes("usr/bin/essai", b"#!/bin/sh\necho essai\n", 0o755, 1_700_000_000).unwrap();
        t.add_file_bytes("usr/share/doc/essai/LISEZMOI", b"essai\n", 0o644, 1_700_000_000).unwrap();
        t
    }

    #[test]
    fn deb_repository_lists_packages() {
        let d = tempfile::tempdir().unwrap();
        let o = crate::deb::DebWriteOpts { depends: vec![Dependency::simple("bash")], provides: vec![], conflicts: vec![], replaces: vec![], scripts: Scripts::default(), ldconfig_trigger: false };
        let mut m = meta("essai", "2.0");
        m.arch = "amd64".into();
        crate::deb::write(&m, &tree(), &o, &d.path().join("essai_2.0-1_amd64.deb")).unwrap();
        write_index(Manager::Apt, d.path()).unwrap();
        let text = std::fs::read_to_string(d.path().join("Packages")).unwrap();
        assert!(text.contains("Package: essai\n"), "{text}");
        assert!(text.contains("Filename: ./essai_2.0-1_amd64.deb\n"));
        let idx = crate::repos::parse_debian_packages(&text, "file:/var/lib/tamga/depot");
        let p = idx.get("essai").unwrap();
        assert_eq!(p.version, "2.0-1");
        let (sha, _, size) = file_hashes(&d.path().join("essai_2.0-1_amd64.deb")).unwrap();
        assert_eq!(p.sha256.as_deref(), Some(sha.as_str()));
        assert_eq!(p.size, size);
        let release = std::fs::read_to_string(d.path().join("Release")).unwrap();
        assert!(release.contains(&format!(" {} {} Packages\n", sha256_hex(text.as_bytes()), text.len())), "{release}");
        assert!(release.contains("Date: ") && release.contains(" UTC\n"));
        // Paquet retiré : la liste se vide.
        std::fs::remove_file(d.path().join("essai_2.0-1_amd64.deb")).unwrap();
        write_index(Manager::Apt, d.path()).unwrap();
        assert_eq!(std::fs::read_to_string(d.path().join("Packages")).unwrap(), "");
    }

    #[test]
    fn rpm_repository_lists_packages() {
        let d = tempfile::tempdir().unwrap();
        let m = meta("essai", "2.0");
        let o = crate::rpm::RpmWriteOpts { requires: vec![Dependency::simple("bash")], provides: vec![], conflicts: vec![], scripts: Scripts::default(), codec: crate::compress::Codec::Gzip };
        crate::rpm::write(&m, &tree(), &o, &d.path().join("essai-2.0-1.x86_64.rpm")).unwrap();
        write_index(Manager::Dnf, d.path()).unwrap();
        let repomd = std::fs::read_to_string(d.path().join("repodata/repomd.xml")).unwrap();
        let (href, sum) = crate::repos::parse_repomd(&repomd).unwrap();
        let gz = std::fs::read(d.path().join(&href)).unwrap();
        assert_eq!(sum.as_deref(), Some(sha256_hex(&gz).as_str()));
        let mut xml = String::new();
        flate2::read::GzDecoder::new(&gz[..]).read_to_string(&mut xml).unwrap();
        assert!(xml.contains("<name>essai</name>"), "{xml}");
        assert!(xml.contains("<location href=\"essai-2.0-1.x86_64.rpm\"/>"));
        assert!(xml.contains("<rpm:entry name=\"bash\"/>"), "{xml}");
        assert!(xml.contains("<file>/usr/bin/essai</file>"));
        assert!(!xml.contains("LISEZMOI"), "seuls les fichiers « principaux » vont dans primary");
        assert!(xml.contains("&amp; &lt;caractères&gt;"));
        let idx = crate::repos::parse_rpm_primary_named(xml.as_bytes(), "file:///var/lib/tamga/depot", &["x86_64".to_string()], "essai").unwrap();
        assert_eq!(idx.get("essai").unwrap().version, "2.0-1");
        // Trois listes, et rien d'autre dans repodata.
        assert_eq!(std::fs::read_dir(d.path().join("repodata")).unwrap().count(), 4);
        write_index(Manager::Dnf, d.path()).unwrap();
        assert_eq!(std::fs::read_dir(d.path().join("repodata")).unwrap().count(), 4);
        // L'en-tête annoncé est bien l'en-tête principal (dnf s'en sert pour les téléchargements partiels).
        let start: usize = xml.split("header-range start=\"").nth(1).unwrap().split('"').next().unwrap().parse().unwrap();
        let rpm = std::fs::read(d.path().join("essai-2.0-1.x86_64.rpm")).unwrap();
        assert_eq!(&rpm[start..start + 3], &[0x8e, 0xad, 0xe8]);
    }

    #[test]
    fn arch_repository_lists_packages() {
        let d = tempfile::tempdir().unwrap();
        let o = crate::pacman::PacmanWriteOpts { depends: vec![Dependency::simple("bash")], provides: vec![], conflicts: vec![], replaces: vec![], install: None };
        crate::pacman::write(&meta("essai", "2.0"), &tree(), &o, &d.path().join("essai-2.0-1-x86_64.pkg.tar.zst")).unwrap();
        write_index(Manager::Pacman, d.path()).unwrap();
        let idx = crate::repos::parse_pacman_db(std::fs::File::open(d.path().join("tamga.db")).unwrap(), "file:///var/lib/tamga/depot").unwrap();
        let p = idx.get("essai").unwrap();
        assert_eq!(p.version, "2.0-1");
        assert_eq!(p.url, "file:///var/lib/tamga/depot/essai-2.0-1-x86_64.pkg.tar.zst");
        let (sha, _, size) = file_hashes(&d.path().join("essai-2.0-1-x86_64.pkg.tar.zst")).unwrap();
        assert_eq!(p.sha256.as_deref(), Some(sha.as_str()));
        assert_eq!(p.size, size);
    }

    #[test]
    fn empty_repositories() {
        for m in [Manager::Apt, Manager::Dnf, Manager::Pacman] {
            let d = tempfile::tempdir().unwrap();
            write_index(m, d.path()).unwrap();
            assert!(d.path().join(m.index_file()).is_file(), "{m:?}");
        }
    }

    #[test]
    fn existing_repository_is_found() {
        let root = tempfile::tempdir().unwrap();
        let r = root.path();
        std::fs::create_dir_all(r.join("etc/apt/sources.list.d")).unwrap();
        std::fs::write(r.join("etc/apt/sources.list"), "deb http://deb.debian.org/debian trixie main\n").unwrap();
        std::fs::write(r.join("etc/apt/sources.list.d/vscode.sources"), "Types: deb\nURIs: https://packages.microsoft.com/repos/code\nSuites: stable\n").unwrap();
        std::fs::write(r.join("etc/apt/sources.list.d/google-chrome.list"), "### THIS FILE IS AUTOMATICALLY CONFIGURED ###\ndeb [arch=amd64] https://dl.google.com/linux/chrome/deb/ stable main\n").unwrap();
        std::fs::write(r.join("etc/apt/sources.list.d/tamga-x.sources"), "URIs: https://example.org/repo\n").unwrap();
        assert!(configured_in("https://packages.microsoft.com/repos/code/", Manager::Apt, r).unwrap().ends_with("vscode.sources"));
        assert!(configured_in("https://dl.google.com/linux/chrome/deb", Manager::Apt, r).unwrap().ends_with("google-chrome.list"));
        assert!(configured_in("https://example.org/repo", Manager::Apt, r).is_none(), "les fichiers de TAMGA ne comptent pas");
        assert!(configured_in("https://packages.microsoft.com/repos", Manager::Apt, r).is_none());
        std::fs::create_dir_all(r.join("etc/yum.repos.d")).unwrap();
        std::fs::write(r.join("etc/yum.repos.d/google-chrome.repo"), "[google-chrome]\nbaseurl=https://dl.google.com/linux/chrome/rpm/stable/x86_64\n").unwrap();
        assert!(configured_in("https://dl.google.com/linux/chrome/rpm/stable/x86_64/", Manager::Dnf, r).is_some());
        assert!(configured_in("https://dl.google.com/linux/chrome/rpm/stable/x86_64", Manager::Zypper, r).is_none());
    }

    #[test]
    fn modes() {
        let apt = Source::Apt { base: "https://x".into(), suite: "stable".into(), component: "main".into(), package: "p".into() };
        let f = |source: Source, key: bool| Followed { id: "p".into(), source, key, installed: None, installed_mark: None, latest: None, checked: None, error: None, system: None };
        assert_eq!(mode_for(&f(apt.clone(), true), Manager::Apt), Mode::Native);
        assert_eq!(mode_for(&f(apt.clone(), false), Manager::Apt), Mode::Local);
        assert_eq!(mode_for(&f(apt, true), Manager::Dnf), Mode::Local, "dépôt APT sur Fedora : converti par TAMGA");
        let rpm = Source::Rpm { base: "https://x".into(), package: "p".into() };
        assert_eq!(mode_for(&f(rpm.clone(), true), Manager::Zypper), Mode::Native);
        assert_eq!(mode_for(&f(rpm, true), Manager::Pacman), Mode::Local);
        assert_eq!(mode_for(&f(Source::Github { repo: "a/b".into() }, false), Manager::Apt), Mode::Local);
    }

    #[test]
    fn configuration_files() {
        let s = native_apt_source("code", "https://packages.microsoft.com/repos/code", "stable", "main", "x86_64");
        assert!(s.contains("Components: main\nArchitectures: amd64\nSigned-By: /etc/apt/keyrings/tamga-code.gpg\n"), "{s}");
        let flat = native_apt_source("x", "https://example.org/apt", "./", "", "aarch64");
        assert!(!flat.contains("Components") && flat.contains("Suites: ./\nArchitectures: arm64\n"), "{flat}");
        let r = native_rpm_repo("chrome", "https://dl.google.com/linux/chrome/rpm/stable/x86_64", Manager::Dnf, true, false, 2);
        assert!(r.contains("[tamga-chrome]\n") && r.contains("gpgcheck=1\nrepo_gpgcheck=0\n"), "{r}");
        assert!(r.contains("gpgkey=file:///etc/pki/rpm-gpg/RPM-GPG-KEY-tamga-chrome-1 file:///etc/pki/rpm-gpg/RPM-GPG-KEY-tamga-chrome-2\n"));
        let z = native_rpm_repo("chrome", "https://x", Manager::Zypper, false, true, 1);
        assert!(z.contains("gpgcheck=1\nrepo_gpgcheck=1\npkg_gpgcheck=0\n") && z.contains("type=rpm-md"), "{z}");
        let e = Engine { path: "/usr/local/libexec/tamga/tamga.AppImage".into(), copy_from: Some("/home/a/TAMGA.AppImage".into()), appimage: true };
        let u = service_unit(&e);
        assert!(u.contains("User=tamga-depot\n") && u.contains("ExecStart=\"/usr/local/libexec/tamga/tamga.AppImage\" suivre depot\n") && u.contains("APPIMAGE_EXTRACT_AND_RUN=1"));
        assert!(u.contains("ProtectHome=yes") && u.contains("NoNewPrivileges=yes"));
        assert!(!service_unit(&Engine { path: "/usr/bin/tamga".into(), copy_from: None, appimage: false }).contains("APPIMAGE"));
        assert!(local_repo_config(Manager::Apt).1.contains("URIs: file:/var/lib/tamga/depot\nSuites: ./\nTrusted: yes\n"));
        assert!(local_repo_config(Manager::Pacman).1.contains("[tamga]\nSigLevel = Optional TrustAll\nServer = file:///var/lib/tamga/depot\n"));
    }

    /// Les scripts sont du shell valable (sh -n), et chacun fait ce qu'il doit.
    #[test]
    fn scripts() {
        let check = |s: &str| {
            let d = tempfile::tempdir().unwrap();
            let p = d.path().join("s.sh");
            std::fs::write(&p, s).unwrap();
            let out = std::process::Command::new("sh").arg("-n").arg(&p).output().unwrap();
            assert!(out.status.success(), "{}\n{s}", String::from_utf8_lossy(&out.stderr));
        };
        let apt = handover_script("code", Manager::Apt, &Kind::NativeApt { package: "code".into(), base: "https://packages.microsoft.com/repos/code/".into() });
        check(&apt);
        assert!(apt.contains("apt-cache policy 'code' 2>/dev/null | grep -qF 'https://packages.microsoft.com/repos/code'"), "{apt}");
        let rpm = handover_script("chrome", Manager::Dnf, &Kind::NativeRpm { package: "google-chrome-stable".into(), keys: 2 });
        check(&rpm);
        assert!(rpm.contains("rpm --import /etc/pki/rpm-gpg/RPM-GPG-KEY-tamga-chrome-2\n"));
        assert!(rpm.contains("dnf -y -q makecache --repo=tamga-chrome"));
        let z = handover_script("chrome", Manager::Zypper, &Kind::NativeRpm { package: "google-chrome-stable".into(), keys: 1 });
        check(&z);
        assert!(z.contains("/etc/zypp/repos.d/tamga-chrome.repo") && z.contains("zypper --non-interactive refresh tamga-chrome"));
        for m in [Manager::Apt, Manager::Dnf, Manager::Zypper, Manager::Pacman] {
            let l = handover_script("bat", m, &Kind::Local { engine: Engine { path: "/usr/local/libexec/tamga/tamga".into(), copy_from: Some("/home/a b/tamga".into()), appimage: false } });
            check(&l);
            assert!(l.contains("useradd --system") && l.contains("systemctl enable --now tamga-depot.timer"));
            assert!(l.contains("install -m 755 '/home/a b/tamga' '/usr/local/libexec/tamga/tamga'"), "{l}");
            assert!(l.contains("restorecon -R /var/lib/tamga"));
            // La fiche est posée après tout le reste.
            assert!(l.find("entree.json").unwrap() > l.find("systemctl enable").unwrap());
        }
        let back = takeback_script("bat");
        check(&back);
        assert!(back.contains("rm -f /etc/tamga/suivi/bat.json") && back.contains("userdel tamga-depot"));
        check(&handover_script("x", Manager::Apt, &Kind::Existing));
    }
}
