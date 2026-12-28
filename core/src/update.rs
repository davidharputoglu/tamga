//! Mise à jour de TAMGA par lui-même.
//! La page « Releases » de GitHub publie `latest.json` : version, numéro de construction et
//! empreinte SHA-256 de chaque fichier. TAMGA reconnaît la façon dont il a été installé
//! (paquet .deb ou .rpm, installateur .sh, AppImage, setup.exe ou version portable de Windows),
//! télécharge le fichier qui correspond, vérifie son empreinte et l'installe.
//! La nouvelle version sert au prochain démarrage (ou tout de suite avec « Redémarrer »).
//!
//! Self-update from the GitHub Releases page: detect the install method, download the
//! matching file, verify its SHA-256 and install it.

use crate::distro::which;
use crate::install::{self, Elevation, InstallPlan};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// Page de téléchargement (pour les copies qui ne peuvent pas se mettre à jour seules).
pub const RELEASES_PAGE: &str = "https://github.com/davidharputoglu/tamga/releases/latest";
/// Fichiers de la dernière version publiée.
const DEFAULT_BASE: &str = "https://github.com/davidharputoglu/tamga/releases/latest/download";
/// Description de la dernière version (publiée avec les installateurs).
pub const LATEST_FILE: &str = "latest.json";
/// Taille maximale d'un fichier téléchargé.
const MAX_SIZE: u64 = 600 * 1024 * 1024;
/// Extension des anciens fichiers mis de côté pendant une mise à jour (fichiers en cours d'utilisation).
const OLD_EXT: &str = "old-tamga";

/// Adresse des fichiers ; `TAMGA_UPDATE_BASE` la remplace (tests).
pub fn base_url() -> String {
    std::env::var("TAMGA_UPDATE_BASE")
        .ok()
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_BASE.to_string())
}

/// Numéro de construction (numéro de la construction automatique sur GitHub), 0 pour une
/// version construite à la main.
pub fn build_number() -> u64 {
    option_env!("TAMGA_BUILD").and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}

/// Commit du code source (7 premiers caractères), vide pour une version construite à la main.
pub fn commit() -> String {
    option_env!("TAMGA_COMMIT").unwrap_or("").trim().chars().take(7).collect()
}

/// Contenu de `latest.json`.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Latest {
    pub version: String,
    #[serde(default)]
    pub build: u64,
    #[serde(default)]
    pub commit: String,
    #[serde(default)]
    pub date: String,
    /// Nom de fichier → empreinte SHA-256.
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

/// Façon dont TAMGA a été installé sur cette machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Method {
    Deb,
    Rpm,
    Sh,
    AppImage,
    WinSetup,
    WinPortable,
    /// Copie construite ou placée à la main : seulement un lien vers la page de téléchargement.
    Manual,
}

/// TAMGA tel qu'il est installé.
#[derive(Clone, Debug, Serialize)]
pub struct Installed {
    pub version: String,
    pub build: u64,
    pub commit: String,
    pub method: Method,
    /// Programme à relancer après la mise à jour.
    pub exe: PathBuf,
    /// Fichier remplacé (AppImage, version portable) ou dossier d'installation (Windows).
    pub target: Option<PathBuf>,
    /// Droits d'administrateur nécessaires (mot de passe, ou contrôle de compte de Windows).
    pub admin: bool,
    /// Construite à la main (sans numéro de construction) : pas de recherche automatique.
    pub dev: bool,
    /// Windows : options de setup.exe qui refont la même installation.
    #[serde(skip)]
    pub setup_args: Vec<String>,
}

/// Résultat d'une recherche de nouvelle version.
#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub current: Installed,
    pub latest: Latest,
    /// La version publiée est plus récente que celle-ci.
    pub newer: bool,
    /// Fichier à télécharger pour cette machine (aucun : page de téléchargement).
    pub asset: Option<String>,
    /// S'installe sans aucune fenêtre (ni mot de passe, ni contrôle de compte).
    pub silent: bool,
    pub page: String,
}

// ---------------------------------------------------------------- versions

fn numbers(v: &str) -> Vec<u64> {
    v.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse().unwrap_or(0)).collect()
}

/// La version (`new_version`, `new_build`) est-elle plus récente ? La version compte d'abord,
/// puis le numéro de construction (la version affichée peut rester la même).
pub fn is_newer(cur_version: &str, cur_build: u64, new_version: &str, new_build: u64) -> bool {
    let (a, b) = (numbers(cur_version), numbers(new_version));
    let n = a.len().max(b.len());
    for i in 0..n {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if y != x {
            return y > x;
        }
    }
    new_build > cur_build
}

// ---------------------------------------------------------------- façon d'être installé

/// Enregistrement de l'installation Windows (`uninstall.json` écrit par setup.exe).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct SetupRecord {
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub all_users: bool,
    #[serde(default)]
    pub dir: PathBuf,
    #[serde(default)]
    pub shortcuts: Vec<PathBuf>,
    #[serde(default)]
    pub assoc: Vec<(String, String)>,
}

/// Options de setup.exe qui refont la même installation, sans fenêtre.
pub fn setup_args(rec: &SetupRecord) -> Vec<String> {
    let links: Vec<String> = rec.shortcuts.iter().map(|p| p.to_string_lossy().replace('/', "\\").to_lowercase()).collect();
    let start_menu = links.iter().any(|l| l.contains("\\start menu\\"));
    let desktop = links.iter().any(|l| !l.contains("\\start menu\\"));
    let mut v = vec!["/S".to_string()];
    if !rec.lang.is_empty() {
        v.push(format!("/LANG={}", rec.lang));
    }
    v.push(if rec.all_users { "/ALLUSERS".into() } else { "/CURRENTUSER".into() });
    v.push(format!("/DESKTOP={}", desktop as u8));
    v.push(format!("/STARTMENU={}", start_menu as u8));
    v.push(format!("/ASSOC={}", !rec.assoc.is_empty() as u8));
    // /D= en dernier (le chemin peut contenir des espaces).
    if !rec.dir.as_os_str().is_empty() {
        v.push(format!("/D={}", rec.dir.display()));
    }
    v
}

/// Chemin du programme sans la mention « (deleted) » de Linux (fichier remplacé entre-temps).
fn clean_exe(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    PathBuf::from(s.strip_suffix(" (deleted)").unwrap_or(&s).to_string())
}

fn dir_writable(dir: Option<&Path>) -> bool {
    let Some(dir) = dir else { return false };
    let probe = dir.join(format!(".tamga-write-test-{}", std::process::id()));
    match std::fs::File::create(&probe) {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Le gestionnaire de paquets connaît-il ce fichier ?
#[cfg(unix)]
fn owned_by(argv: &[&str]) -> bool {
    which(argv[0]).is_some()
        && Command::new(argv[0]).args(&argv[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

#[cfg(unix)]
fn detect_os(i: &mut Installed) {
    if let Some(ai) = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file()) {
        i.method = Method::AppImage;
        i.admin = !dir_writable(ai.parent());
        i.exe = ai.clone();
        i.target = Some(ai);
        return;
    }
    let exe = i.exe.to_string_lossy().to_string();
    if !(exe.starts_with("/usr/") || exe.starts_with("/opt/")) {
        return;
    }
    i.method = if owned_by(&["dpkg-query", "-S", &exe]) {
        Method::Deb
    } else if owned_by(&["rpm", "-qf", &exe]) {
        Method::Rpm
    } else if Path::new("/var/lib/tamga/tamga.uninstall").is_file() {
        Method::Sh
    } else {
        return;
    };
    i.admin = !install::is_root();
}

#[cfg(windows)]
fn detect_os(i: &mut Installed) {
    if let Some(p) = std::env::var_os("TAMGA_PORTABLE_EXE").map(PathBuf::from).filter(|p| p.is_file()) {
        i.method = Method::WinPortable;
        i.admin = !dir_writable(p.parent());
        i.exe = p.clone();
        i.target = Some(p);
        return;
    }
    let Some(dir) = i.exe.parent() else { return };
    if let Ok(text) = std::fs::read_to_string(dir.join("uninstall.json")) {
        if let Ok(mut rec) = serde_json::from_str::<SetupRecord>(&text) {
            if rec.dir.as_os_str().is_empty() {
                rec.dir = dir.to_path_buf();
            }
            i.method = Method::WinSetup;
            i.admin = rec.all_users;
            i.target = Some(rec.dir.clone());
            i.setup_args = setup_args(&rec);
        }
    }
}

#[cfg(not(any(unix, windows)))]
fn detect_os(_: &mut Installed) {}

/// Reconnaît comment ce TAMGA a été installé.
pub fn detect() -> Installed {
    let raw = std::env::current_exe().unwrap_or_default();
    let build = build_number();
    let mut i = Installed {
        version: crate::TAMGA_VERSION.to_string(),
        build,
        commit: commit(),
        method: Method::Manual,
        exe: clean_exe(&raw),
        target: None,
        admin: false,
        dev: build == 0,
        setup_args: Vec::new(),
    };
    detect_os(&mut i);
    i
}

// ---------------------------------------------------------------- fichier à télécharger

/// Nom du fichier publié qui correspond à cette façon d'être installé et à ce processeur
/// (`arch` : architecture canonique de TAMGA, comme `version::host_arch()`).
pub fn pick_asset<'a>(method: Method, arch: &str, files: impl IntoIterator<Item = &'a String>) -> Option<String> {
    let arch = crate::version::canonical_arch(arch);
    let (deb, rpm, sh, appimage) = match arch.as_str() {
        "x86_64" => ("amd64", "x86_64", "x86_64", Some("amd64")),
        "aarch64" => ("arm64", "aarch64", "aarch64", Some("aarch64")),
        "armv7" => ("armhf", "armhfp", "armhf", None),
        _ => return None,
    };
    let ok = |n: &str| -> bool {
        match method {
            Method::Deb => n.starts_with("TAMGA_") && n.ends_with(&format!("_{deb}.deb")),
            Method::Rpm => n.starts_with("TAMGA-") && n.ends_with(&format!(".{rpm}.rpm")),
            Method::Sh => n.starts_with("tamga-") && n.ends_with(&format!("-{sh}.sh")),
            Method::AppImage => appimage.map(|a| n.starts_with("TAMGA_") && n.ends_with(&format!("_{a}.AppImage"))).unwrap_or(false),
            // Windows sur ARM fait tourner les programmes x64.
            Method::WinSetup => n.starts_with("tamga-") && n.ends_with("-windows-x64-setup.exe"),
            Method::WinPortable => n.starts_with("tamga-") && n.ends_with("-windows-x64-portable.exe"),
            Method::Manual => false,
        }
    };
    files.into_iter().find(|n| ok(n)).cloned()
}

/// Compare la version installée et la version publiée.
pub fn compare(current: Installed, latest: Latest, arch: &str) -> Check {
    let newer = is_newer(&current.version, current.build, &latest.version, latest.build);
    let asset = pick_asset(current.method, arch, latest.files.keys());
    let silent = asset.is_some() && !current.admin;
    Check { current, latest, newer, asset, silent, page: RELEASES_PAGE.to_string() }
}

fn is_local(url: &str) -> bool {
    ["://127.0.0.1", "://localhost", "://[::1]"].iter().any(|h| url.contains(h))
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .redirects(8)
        // Serveur de test sur cette machine : jamais par le proxy.
        .try_proxy_from_env(!is_local(&base_url()))
        .user_agent(&format!("TAMGA/{} (update)", crate::TAMGA_VERSION))
        .build()
}

fn net_error(e: ureq::Error) -> anyhow::Error {
    match e {
        ureq::Error::Status(code, _) => anyhow::anyhow!("err.update_network : HTTP {code}"),
        ureq::Error::Transport(t) => anyhow::anyhow!("err.update_network : {t}"),
    }
}

/// Lit `latest.json` sur GitHub.
pub fn fetch_latest() -> Result<Latest> {
    let url = format!("{}/{LATEST_FILE}", base_url());
    crate::vlog!("mise à jour", "lecture de {url}");
    let text = agent().get(&url).call().map_err(net_error)?.into_string().context("err.update_network : latest.json")?;
    // Un fichier écrit par Windows peut commencer par la marque d'ordre des octets (BOM).
    let latest: Latest = serde_json::from_str(text.trim_start_matches('\u{feff}')).context("err.update_network : latest.json")?;
    crate::vlog!("mise à jour", "publiée : {} construction {} ({})", latest.version, latest.build, latest.commit);
    Ok(latest)
}

/// Cherche une nouvelle version.
pub fn check() -> Result<Check> {
    let current = detect();
    let latest = fetch_latest()?;
    let c = compare(current, latest, &crate::version::host_arch());
    crate::vlog!(
        "mise à jour",
        "installée : {} construction {} ({:?}) — plus récente publiée : {} — fichier : {}",
        c.current.version,
        c.current.build,
        c.current.method,
        c.newer,
        c.asset.clone().unwrap_or_default()
    );
    Ok(c)
}

// ---------------------------------------------------------------- téléchargement

/// Dossier des fichiers téléchargés.
pub fn cache_dir() -> PathBuf {
    dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("tamga").join("update")
}

/// Fichier « nouveau » placé à côté du fichier remplacé (renommé ensuite par-dessus).
fn new_beside(target: &Path) -> PathBuf {
    let mut s = target.as_os_str().to_os_string();
    s.push(".new-tamga");
    PathBuf::from(s)
}

/// Télécharge le fichier de la nouvelle version et vérifie son empreinte SHA-256.
/// `progress(reçu, total)` ; total = 0 si inconnu.
pub fn download(c: &Check, progress: &mut dyn FnMut(u64, u64)) -> Result<PathBuf> {
    let name = c.asset.clone().context("err.update_no_asset")?;
    if name.contains('/') || name.contains('\\') || name.starts_with('.') {
        bail!("err.update_no_asset : {name}");
    }
    let want = c.latest.files.get(&name).map(|s| s.trim().to_ascii_lowercase()).context("err.update_no_asset")?;
    let dest = match (c.current.method, &c.current.target) {
        (Method::AppImage | Method::WinPortable, Some(t)) => new_beside(t),
        _ => cache_dir().join(&name),
    };
    if let Some(d) = dest.parent() {
        std::fs::create_dir_all(d).with_context(|| format!("err.update_not_writable : {}", d.display()))?;
    }
    let mut part = dest.as_os_str().to_os_string();
    part.push(".part");
    let part = PathBuf::from(part);
    let url = format!("{}/{name}", base_url());
    crate::vlog!("mise à jour", "téléchargement de {url} → {}", dest.display());
    let resp = agent().get(&url).call().map_err(net_error)?;
    let total: u64 = resp.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if total > MAX_SIZE {
        bail!("err.update_network : {total} octets");
    }
    let mut reader = resp.into_reader().take(MAX_SIZE + 1);
    let mut out = std::fs::File::create(&part).with_context(|| format!("err.update_not_writable : {}", part.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    let mut done = 0u64;
    progress(0, total);
    loop {
        let n = match reader.read(&mut buf) {
            Ok(n) => n,
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                bail!("err.update_network : {e}");
            }
        };
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        hasher.update(&buf[..n]);
        done += n as u64;
        progress(done, total);
    }
    out.flush()?;
    drop(out);
    let got = hex::encode(hasher.finalize());
    if got != want || done > MAX_SIZE {
        let _ = std::fs::remove_file(&part);
        bail!("err.update_checksum : {name}");
    }
    std::fs::rename(&part, &dest)?;
    crate::vlog!("mise à jour", "{name} : {done} octets, empreinte SHA-256 vérifiée");
    Ok(dest)
}

// ---------------------------------------------------------------- installation

fn run_admin(mut argv: Vec<String>, elevation: Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    if !install::is_root() {
        match elevation {
            Elevation::Pkexec => {
                if which("pkexec").is_none() {
                    bail!("err.no_pkexec");
                }
                argv.insert(0, "pkexec".into());
            }
            Elevation::Sudo => argv.insert(0, "sudo".into()),
        }
    }
    let display = argv.join(" ");
    let code = install::run(&InstallPlan { argv, display }, on_line)?;
    if code != 0 {
        bail!("err.update_failed : code {code}");
    }
    Ok(())
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// Commande qui installe le .deb, même s'il porte le même numéro de version que celui installé.
fn deb_argv(file: &str) -> Vec<String> {
    if which("apt-get").is_some() {
        s(&["env", "DEBIAN_FRONTEND=noninteractive", "apt-get", "install", "--reinstall", "-y", "--allow-downgrades", file])
    } else {
        s(&["dpkg", "-i", file])
    }
}

fn rpm_query(args: &[&str]) -> Option<String> {
    let o = Command::new("rpm").args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// Commande qui installe le .rpm ; « reinstall » quand le même numéro de version est déjà installé.
fn rpm_argv(file: &str) -> Vec<String> {
    let same = rpm_query(&["-qp", "--qf", "%{NAME} %{VERSION}-%{RELEASE}", file])
        .and_then(|nv| {
            let (name, ver) = nv.split_once(' ')?;
            let installed = rpm_query(&["-q", "--qf", "%{VERSION}-%{RELEASE}\\n", name])?;
            Some(installed.lines().any(|l| l.trim() == ver))
        })
        .unwrap_or(false);
    if which("dnf").is_some() {
        s(&["dnf", if same { "reinstall" } else { "install" }, "-y", file])
    } else if which("zypper").is_some() {
        s(&["zypper", "--non-interactive", "install", "--force", "--allow-unsigned-rpm", file])
    } else if which("yum").is_some() {
        s(&["yum", if same { "reinstall" } else { "install" }, "-y", file])
    } else {
        s(&["rpm", "-Uvh", "--replacepkgs", file])
    }
}

/// Remplace un fichier (AppImage, version portable) par le nouveau, placé juste à côté.
/// Le fichier en cours d'utilisation est renommé d'abord (Windows l'accepte), puis supprimé
/// au prochain démarrage.
fn replace_file(new: &Path, target: &Path) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(new, std::fs::Permissions::from_mode(0o755))?;
    }
    let old = target.with_extension(OLD_EXT);
    let _ = std::fs::remove_file(&old);
    if cfg!(windows) {
        std::fs::rename(target, &old).with_context(|| format!("err.update_not_writable : {}", target.display()))?;
        if let Err(e) = std::fs::rename(new, target) {
            let _ = std::fs::rename(&old, target);
            bail!("err.update_not_writable : {} ({e})", target.display());
        }
    } else {
        // Linux : le programme en cours garde l'ancien fichier ouvert ; le renommage est immédiat.
        std::fs::rename(new, target).with_context(|| format!("err.update_not_writable : {}", target.display()))?;
    }
    Ok(())
}

#[cfg(windows)]
fn run_setup(file: &Path, args: &[String], admin: bool) -> Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const ERROR_CANCELLED: i32 = 1223;
    let code = if admin {
        // Installation pour tous les utilisateurs : Windows demande l'accord (contrôle de compte).
        let q = |s: &str| s.replace('\'', "''");
        let script = format!(
            "try {{ $p = Start-Process -FilePath '{}' -ArgumentList '{}' -Verb RunAs -Wait -PassThru; exit $p.ExitCode }} catch {{ exit {ERROR_CANCELLED} }}",
            q(&file.to_string_lossy()),
            q(&args.join(" "))
        );
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .status()?
            .code()
    } else {
        Command::new(file).args(args).creation_flags(CREATE_NO_WINDOW).status()?.code()
    };
    match code {
        Some(0) => Ok(()),
        Some(ERROR_CANCELLED) => bail!("err.install_cancelled"),
        c => bail!("err.update_failed : code {}", c.unwrap_or(-1)),
    }
}

#[cfg(not(windows))]
fn run_setup(_file: &Path, _args: &[String], _admin: bool) -> Result<()> {
    bail!("err.update_no_asset")
}

/// Installe le fichier téléchargé. `on_line` reçoit ce qu'affiche le gestionnaire de paquets.
pub fn install(c: &Check, file: &Path, elevation: Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    let f = file.to_string_lossy().to_string();
    crate::vlog!("mise à jour", "installation de {f} ({:?})", c.current.method);
    let r = match c.current.method {
        Method::Deb => run_admin(deb_argv(&f), elevation, on_line),
        Method::Rpm => run_admin(rpm_argv(&f), elevation, on_line),
        Method::Sh => run_admin(s(&["sh", &f, "--yes"]), elevation, on_line),
        Method::AppImage | Method::WinPortable => {
            let target = c.current.target.as_deref().context("err.update_no_asset")?;
            replace_file(file, target)
        }
        Method::WinSetup => run_setup(file, &c.current.setup_args, c.current.admin),
        Method::Manual => bail!("err.update_no_asset"),
    };
    // Paquets : le fichier téléchargé ne sert plus.
    if matches!(c.current.method, Method::Deb | Method::Rpm | Method::Sh | Method::WinSetup) {
        let _ = std::fs::remove_file(file);
    }
    r
}

/// Cherche, télécharge et installe (mode texte : `tamga update`).
pub fn update_now(c: &Check, elevation: Elevation, progress: &mut dyn FnMut(u64, u64), on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    let file = download(c, progress)?;
    install(c, &file, elevation, on_line)
}

// ---------------------------------------------------------------- redémarrage et ménage

/// Relance TAMGA (la nouvelle version). L'appelant quitte ensuite.
pub fn relaunch(cur: &Installed) -> Result<()> {
    let mut cmd = Command::new(&cur.exe);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // AppImage : les variables qui pointent dans l'ancienne AppImage (montée dans /tmp) sont
    // retirées ; la nouvelle AppImage pose les siennes.
    for (k, v) in std::env::vars_os() {
        let val = v.to_string_lossy();
        let old_appimage = |p: &str| p.contains("/.mount_") || p.contains("/appimage_extracted_");
        if !old_appimage(&val) {
            continue;
        }
        if val.contains(':') {
            let kept: Vec<&str> = val.split(':').filter(|p| !old_appimage(p)).collect();
            cmd.env(&k, kept.join(":"));
        } else {
            cmd.env_remove(&k);
        }
    }
    for k in ["APPIMAGE", "APPDIR", "ARGV0", "OWD", "TAMGA_PORTABLE_EXE"] {
        cmd.env_remove(k);
    }
    crate::vlog!("mise à jour", "redémarrage : {}", cur.exe.display());
    cmd.spawn().with_context(|| format!("{}", cur.exe.display()))?;
    Ok(())
}

fn remove_old_files(dir: &Path, depth: u32) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        match e.file_type() {
            Ok(t) if t.is_dir() && depth > 0 => remove_old_files(&p, depth - 1),
            Ok(t) if t.is_file() && p.extension().map(|x| x == OLD_EXT).unwrap_or(false) => {
                let _ = std::fs::remove_file(&p);
            }
            _ => {}
        }
    }
}

/// Le dossier d'extraction d'un programme portable : « <nom>-<16 chiffres hexadécimaux> ».
fn portable_cache_stem(name: &str) -> Option<&str> {
    let (stem, tag) = name.rsplit_once('-')?;
    (tag.len() == 16 && tag.chars().all(|c| c.is_ascii_hexdigit())).then_some(stem)
}

/// Ménage au démarrage : anciens fichiers mis de côté, téléchargements restés, anciens
/// dossiers de la version portable.
pub fn cleanup() {
    let cur = detect();
    if let Ok(rd) = std::fs::read_dir(cache_dir()) {
        for e in rd.flatten() {
            let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs() > 3600).unwrap_or(true);
            if old {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    match (cur.method, &cur.target) {
        (Method::AppImage, Some(t)) => {
            let n = new_beside(t);
            let _ = std::fs::remove_file(&n);
            let mut p = n.into_os_string();
            p.push(".part");
            let _ = std::fs::remove_file(PathBuf::from(p));
        }
        (Method::WinPortable, Some(t)) => {
            let _ = std::fs::remove_file(t.with_extension(OLD_EXT));
            let n = new_beside(t);
            let _ = std::fs::remove_file(&n);
            // Dossiers d'extraction des versions précédentes (même nom, autre empreinte).
            let exe = std::env::current_exe().map(|p| clean_exe(&p)).unwrap_or_default();
            if let Some(mine) = exe.parent() {
                let my_name = mine.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if let (Some(stem), Some(parent)) = (portable_cache_stem(&my_name), mine.parent()) {
                    if let Ok(rd) = std::fs::read_dir(parent) {
                        for e in rd.flatten() {
                            let n = e.file_name().to_string_lossy().to_string();
                            if n != my_name && portable_cache_stem(&n) == Some(stem) && e.path().is_dir() {
                                let _ = std::fs::remove_dir_all(e.path());
                            }
                        }
                    }
                }
            }
        }
        (Method::WinSetup, Some(dir)) => remove_old_files(dir, 4),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    const FILES: &[&str] = &[
        "SHA256SUMS.txt",
        "TAMGA-0.1-1.aarch64.rpm",
        "TAMGA-0.1-1.armhfp.rpm",
        "TAMGA-0.1-1.x86_64.rpm",
        "tamga-0.1-aarch64.sh",
        "tamga-0.1-armhf.sh",
        "tamga-0.1-source.tar.gz",
        "tamga-0.1-windows-x64-portable.exe",
        "tamga-0.1-windows-x64-setup.exe",
        "tamga-0.1-x86_64.sh",
        "TAMGA_0.1_aarch64.AppImage",
        "TAMGA_0.1_amd64.AppImage",
        "TAMGA_0.1_amd64.deb",
        "TAMGA_0.1_arm64.deb",
        "TAMGA_0.1_armhf.deb",
    ];

    #[test]
    fn newer_versions() {
        assert!(is_newer("0.1", 10, "0.1", 11));
        assert!(!is_newer("0.1", 11, "0.1", 11));
        assert!(!is_newer("0.1", 12, "0.1", 11));
        assert!(is_newer("0.1", 50, "0.2", 1));
        assert!(!is_newer("0.2", 1, "0.1", 50));
        assert!(is_newer("0.1", 0, "0.1", 1));
        assert!(!is_newer("0.1.0", 5, "0.1", 5));
        assert!(is_newer("0.9", 5, "0.10", 1));
        // 0.1 (constructions de décembre 2026) → 0.1.1 : toujours plus récente.
        assert!(is_newer("0.1", 17, "0.1.1", 1));
        assert!(!is_newer("0.1.1", 1, "0.1", 99));
        // 0.1.1 → 0.1.2
        assert!(is_newer("0.1.1", 1, "0.1.2", 1));
        assert!(!is_newer("0.1.2", 1, "0.1.1", 9));
        assert!(is_newer("0.1.2", 1, "0.1.3", 1));
        assert!(is_newer("0.1.3", 1, "0.1.4", 1));
        assert!(is_newer("0.1.4", 1, "0.1.5", 1));
        assert!(is_newer("0.1.5", 1, "0.1.6", 1));
        assert!(is_newer("0.1.6", 1, "0.1.7", 1));
        assert!(is_newer("0.1.7", 1, "0.1.8", 1));
        assert!(is_newer("0.1.8", 1, "0.1.9", 1));
        assert!(is_newer("0.1.9", 1, "0.1.10", 1));
        assert!(is_newer("0.1.10", 1, "0.1.11", 1));
        assert!(is_newer("0.1.11", 1, "0.1.12", 1));
        assert!(is_newer("0.1.12", 1, "0.1.13", 1));
        assert!(is_newer("0.1.13", 1, "0.1.14", 1));
        assert!(is_newer("0.1.14", 1, "0.1.15", 1));
        assert!(is_newer("0.1.15", 1, "0.1.16", 1));
        assert!(is_newer("0.1.16", 1, "0.1.17", 1));
        assert!(is_newer("0.1.17", 1, "0.1.18", 1));
        assert!(is_newer("0.1.18", 1, "0.1.19", 1));
        assert!(is_newer("0.1.19", 1, "0.1.20", 1));
        assert!(is_newer("0.1.20", 1, "0.1.21", 1));
        assert!(is_newer("0.1.21", 1, "0.1.22", 1));
        assert!(is_newer("0.1.22", 1, "0.1.23", 1));
        assert!(is_newer("0.1.23", 1, "0.1.24", 1));
        assert!(is_newer("0.1.24", 1, "0.1.25", 1));
        assert!(is_newer("0.1.25", 1, "0.1.26", 1));
        assert!(is_newer("0.1.26", 1, "0.1.27", 1));
        assert!(is_newer("0.1.27", 1, "0.1.28", 1));
        assert!(is_newer("0.1.28", 1, "0.1.29", 1));
        assert!(is_newer("0.1.29", 1, "0.1.30", 1));
        assert!(is_newer("0.1.30", 1, "0.1.31", 1));
        assert!(is_newer("0.1.31", 1, "0.1.32", 1));
        assert!(is_newer("0.1.32", 1, "0.1.33", 1));
        assert!(is_newer("0.1.33", 1, "0.1.34", 1));
        assert!(is_newer("0.1.34", 1, "0.1.35", 1));
        assert!(is_newer("0.1.35", 1, "0.1.36", 1));
        assert!(is_newer("0.1.36", 1, "0.1.37", 1));
        assert!(is_newer("0.1.37", 1, "0.1.38", 1));
        assert!(is_newer("0.1.38", 1, "0.1.39", 1));
        assert!(is_newer("0.1.39", 1, "0.1.40", 1));
        assert!(is_newer("0.1.40", 1, "0.1.41", 1));
        assert!(is_newer("0.1.41", 1, "0.1.42", 1));
        assert!(is_newer("0.1.42", 1, "0.1.43", 1));
        assert!(is_newer("0.1.43", 1, "0.1.44", 1));
        assert!(is_newer("0.1.44", 1, "0.1.45", 1));
        assert!(is_newer("0.1.45", 1, "0.1.46", 1));
        assert!(is_newer("0.1.46", 1, "0.1.47", 1));
        assert!(is_newer("0.1.47", 1, "0.1.48", 1));
        assert!(is_newer("0.1.48", 1, "0.1.49", 1));
    }

    #[test]
    fn assets_for_each_install() {
        let f = names(FILES);
        let p = |m, a| pick_asset(m, a, f.iter());
        assert_eq!(p(Method::Deb, "x86_64").as_deref(), Some("TAMGA_0.1_amd64.deb"));
        assert_eq!(p(Method::Deb, "aarch64").as_deref(), Some("TAMGA_0.1_arm64.deb"));
        assert_eq!(p(Method::Deb, "armv7").as_deref(), Some("TAMGA_0.1_armhf.deb"));
        assert_eq!(p(Method::Rpm, "x86_64").as_deref(), Some("TAMGA-0.1-1.x86_64.rpm"));
        assert_eq!(p(Method::Rpm, "armhf").as_deref(), Some("TAMGA-0.1-1.armhfp.rpm"));
        assert_eq!(p(Method::Sh, "amd64").as_deref(), Some("tamga-0.1-x86_64.sh"));
        assert_eq!(p(Method::Sh, "armv7l").as_deref(), Some("tamga-0.1-armhf.sh"));
        assert_eq!(p(Method::AppImage, "x86_64").as_deref(), Some("TAMGA_0.1_amd64.AppImage"));
        assert_eq!(p(Method::AppImage, "aarch64").as_deref(), Some("TAMGA_0.1_aarch64.AppImage"));
        assert_eq!(p(Method::AppImage, "armv7"), None);
        assert_eq!(p(Method::WinSetup, "x86_64").as_deref(), Some("tamga-0.1-windows-x64-setup.exe"));
        assert_eq!(p(Method::WinPortable, "aarch64").as_deref(), Some("tamga-0.1-windows-x64-portable.exe"));
        assert_eq!(p(Method::Manual, "x86_64"), None);
        assert_eq!(p(Method::Deb, "riscv64"), None);
    }

    #[test]
    fn same_windows_install_again() {
        let rec: SetupRecord = serde_json::from_str(
            r#"{"id":"tamga","name":"TAMGA","version":"0.1","lang":"fr","all_users":false,
            "dir":"C:\\Users\\Ali\\AppData\\Local\\Programs\\TAMGA","files":["tamga.exe"],
            "shortcuts":["C:\\Users\\Ali\\AppData\\Roaming\\Microsoft\\Windows\\Start Menu\\Programs\\TAMGA.lnk"],
            "registry":[],"assoc":[]}"#,
        )
        .unwrap();
        assert_eq!(
            setup_args(&rec),
            names(&["/S", "/LANG=fr", "/CURRENTUSER", "/DESKTOP=0", "/STARTMENU=1", "/ASSOC=0", "/D=C:\\Users\\Ali\\AppData\\Local\\Programs\\TAMGA"])
        );
        let rec = SetupRecord {
            lang: "ar".into(),
            all_users: true,
            dir: PathBuf::from("C:\\Program Files\\TAMGA"),
            shortcuts: vec![PathBuf::from("C:\\Users\\Public\\Desktop\\TAMGA.lnk"), PathBuf::from("C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs\\TAMGA.lnk")],
            assoc: vec![(".deb".into(), String::new())],
        };
        assert_eq!(setup_args(&rec), names(&["/S", "/LANG=ar", "/ALLUSERS", "/DESKTOP=1", "/STARTMENU=1", "/ASSOC=1", "/D=C:\\Program Files\\TAMGA"]));
    }

    #[test]
    fn compare_and_silence() {
        let latest = Latest { version: "0.1".into(), build: 9, files: FILES.iter().map(|n| (n.to_string(), "00".into())).collect(), ..Default::default() };
        let mut cur = Installed {
            version: "0.1".into(),
            build: 8,
            commit: String::new(),
            method: Method::AppImage,
            exe: PathBuf::from("/home/a/TAMGA.AppImage"),
            target: Some(PathBuf::from("/home/a/TAMGA.AppImage")),
            admin: false,
            dev: false,
            setup_args: vec![],
        };
        let c = compare(cur.clone(), latest.clone(), "x86_64");
        assert!(c.newer && c.silent);
        assert_eq!(c.asset.as_deref(), Some("TAMGA_0.1_amd64.AppImage"));
        cur.method = Method::Deb;
        cur.admin = true;
        let c = compare(cur.clone(), latest.clone(), "x86_64");
        assert!(c.newer && !c.silent);
        cur.method = Method::Manual;
        cur.build = 9;
        let c = compare(cur, latest, "x86_64");
        assert!(!c.newer && c.asset.is_none() && !c.silent);
    }

    #[test]
    fn portable_folders() {
        assert_eq!(portable_cache_stem("tamga-0123456789abcdef"), Some("tamga"));
        assert_eq!(portable_cache_stem("mon-prog-0123456789ABCDEF"), Some("mon-prog"));
        assert_eq!(portable_cache_stem("tamga-0.1"), None);
        assert_eq!(clean_exe(Path::new("/usr/bin/tamga (deleted)")), PathBuf::from("/usr/bin/tamga"));
    }

    #[test]
    fn download_checks_the_fingerprint() {
        use std::io::BufRead;
        // Petit serveur HTTP local : latest.json et un faux fichier AppImage.
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("TAMGA.AppImage");
        std::fs::write(&target, b"ancienne version").unwrap();
        let body = b"nouvelle version de TAMGA".to_vec();
        let sha = hex::encode(Sha256::digest(&body));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let served = body.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(2).flatten() {
                let mut r = std::io::BufReader::new(stream.try_clone().unwrap());
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap() <= 2 {
                        break;
                    }
                }
                let mut w = stream;
                let _ = write!(w, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", served.len());
                let _ = w.write_all(&served);
            }
        });
        std::env::set_var("TAMGA_UPDATE_BASE", format!("http://127.0.0.1:{port}"));
        let mut files = BTreeMap::new();
        files.insert("TAMGA_0.1_amd64.AppImage".to_string(), sha);
        let latest = Latest { version: "0.1".into(), build: 2, files, ..Default::default() };
        let cur = Installed {
            version: "0.1".into(),
            build: 1,
            commit: String::new(),
            method: Method::AppImage,
            exe: target.clone(),
            target: Some(target.clone()),
            admin: false,
            dev: false,
            setup_args: vec![],
        };
        let c = compare(cur, latest, "x86_64");
        let mut seen = 0;
        let f = download(&c, &mut |d, _| seen = d).unwrap();
        assert_eq!(seen, body.len() as u64);
        install(&c, &f, Elevation::Sudo, |_| {}).unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), body);
        // Empreinte différente : refusé, rien n'est remplacé.
        let mut bad = c.clone();
        bad.latest.files.insert("TAMGA_0.1_amd64.AppImage".into(), "00".repeat(32));
        let e = download(&bad, &mut |_, _| {}).unwrap_err();
        assert!(format!("{e:#}").starts_with("err.update_checksum"), "{e:#}");
        assert!(!new_beside(&target).exists());
        std::env::remove_var("TAMGA_UPDATE_BASE");
    }
}
