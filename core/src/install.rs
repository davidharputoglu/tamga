//! Installation directe d'un paquet converti (comme « alien -i » / AlienGUI).
//! Direct installation of a converted package with the system's package manager.

use crate::distro::{which, SystemInfo};
use crate::model::{Family, Format};
use anyhow::{bail, Result};
use serde::Serialize;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

/// Comment obtenir les droits administrateur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elevation {
    /// Fenêtre graphique de mot de passe (interface).
    Pkexec,
    /// Mot de passe dans le terminal (mode texte).
    Sudo,
}

#[derive(Clone, Debug, Serialize)]
pub struct InstallPlan {
    /// Commande complète à lancer.
    pub argv: Vec<String>,
    /// Même commande, lisible (affichée à l'utilisateur).
    pub display: String,
}

/// Fichier déjà vérifié par TAMGA avec la clé de l'éditeur (signature du dépôt ou du paquet) : zypper
/// ne le vérifie pas une seconde fois. Sans cela, il refuse un paquet signé par une clé qui n'est pas
/// dans le trousseau de rpm (« Signature verification failed »), et l'ajouter à ce trousseau ferait
/// confiance à l'éditeur pour tout le système. dnf ne vérifie pas les fichiers locaux.
pub fn trust_verified(plan: &mut InstallPlan) {
    if let Some(i) = plan.argv.iter().position(|a| a == "zypper") {
        if !plan.argv.iter().any(|a| a == "--no-gpg-checks") {
            plan.argv.insert(i + 1, "--no-gpg-checks".into());
            plan.display = plan.display.replacen("zypper ", "zypper --no-gpg-checks ", 1);
        }
    }
}

pub(crate) fn is_root() -> bool {
    std::env::var("USER").map(|u| u == "root").unwrap_or(false)
        || Command::new("id").arg("-u").output().map(|o| String::from_utf8_lossy(&o.stdout).trim() == "0").unwrap_or(false)
}

fn exists(p: &str) -> bool {
    Path::new(p).exists()
}

/// Ce système sait-il installer ce format ? Retourne la commande (sans élévation).
pub fn native_command(format: Format, file: &str, sys: &SystemInfo) -> Option<Vec<String>> {
    native_command_many(format, &[file.to_string()], sys)
}

/// Même chose pour plusieurs paquets installés ensemble, en une seule commande
/// (le gestionnaire s'occupe de l'ordre et des dépendances entre eux).
pub fn native_command_many(format: Format, files: &[String], sys: &SystemInfo) -> Option<Vec<String>> {
    let base = native_command_one(format, "\u{0}", sys)?;
    if files.len() > 1 && format == Format::Sh {
        // Installateurs .sh : l'un après l'autre.
        let script = files.iter().map(|f| format!("sh '{}' --yes", f.replace('\'', "'\\''"))).collect::<Vec<_>>().join(" && ");
        return Some(vec!["sh".into(), "-c".into(), script]);
    }
    let mut out = Vec::new();
    for a in base {
        if a == "\u{0}" {
            out.extend(files.iter().cloned());
        } else {
            out.push(a);
        }
    }
    Some(out)
}

fn native_command_one(format: Format, file: &str, sys: &SystemInfo) -> Option<Vec<String>> {
    // Sous Windows, les paquets Linux s'installent sur l'ordinateur Linux, pas ici.
    if cfg!(windows) {
        return None;
    }
    let s = |v: &[&str]| -> Vec<String> { v.iter().map(|x| x.to_string()).collect() };
    let fam = sys.family;
    match format {
        Format::Deb if fam == Some(Family::Debian) || (fam.is_none() && which("dpkg").is_some()) => {
            if which("apt-get").is_some() {
                Some(s(&["env", "DEBIAN_FRONTEND=noninteractive", "apt-get", "install", "-y", file]))
            } else {
                Some(s(&["dpkg", "-i", file]))
            }
        }
        Format::Rpm if matches!(fam, Some(Family::Fedora) | Some(Family::Suse)) || (fam.is_none() && which("rpm").is_some() && which("dpkg").is_none()) => {
            if which("dnf").is_some() {
                Some(s(&["dnf", "install", "-y", file]))
            } else if which("zypper").is_some() {
                Some(s(&["zypper", "--non-interactive", "install", "--allow-unsigned-rpm", file]))
            } else if which("yum").is_some() {
                Some(s(&["yum", "install", "-y", file]))
            } else {
                Some(s(&["rpm", "-Uvh", file]))
            }
        }
        Format::Arch if which("pacman").is_some() && fam != Some(Family::Debian) => Some(s(&["pacman", "-U", "--noconfirm", file])),
        Format::Slack if exists("/sbin/upgradepkg") => Some(s(&["/sbin/upgradepkg", "--install-new", file])),
        Format::Slack if exists("/sbin/installpkg") => Some(s(&["/sbin/installpkg", file])),
        Format::Sh => Some(s(&["sh", file, "--yes"])),
        // Snap et Flatpak faits par TAMGA : pas signés, Snap « classique », Flatpak pour tous
        // les utilisateurs (sa base est prise sur Flathub).
        Format::Snap if which("snap").is_some() => {
            if crate::snap::confinement(Path::new(file)).as_deref() == Some("classic") {
                Some(s(&["snap", "install", "--dangerous", "--classic", file]))
            } else {
                Some(s(&["snap", "install", "--dangerous", file]))
            }
        }
        Format::Flatpak if which("flatpak").is_some() => Some(s(&["flatpak", "install", "--system", "--noninteractive", "-y", file])),
        _ => None,
    }
}

/// Formats installables directement sur cette machine.
pub fn installable_formats(sys: &SystemInfo) -> Vec<Format> {
    Format::all().into_iter().filter(|f| native_command(*f, "/x", sys).is_some()).collect()
}

/// Prépare la commande d'installation.
pub fn plan(format: Format, file: &Path, sys: &SystemInfo, elevation: Elevation) -> Result<InstallPlan> {
    let abs = std::fs::canonicalize(file).unwrap_or_else(|_| file.to_path_buf());
    let abs = abs.to_string_lossy().to_string();
    let Some(mut argv) = native_command(format, &abs, sys) else { bail!("err.install_not_here") };
    if !is_root() {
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
    let display = argv.iter().map(|a| if a.contains(' ') { format!("'{a}'") } else { a.clone() }).collect::<Vec<_>>().join(" ");
    Ok(InstallPlan { argv, display })
}

/// Prépare une seule commande pour installer plusieurs paquets du même format.
pub fn plan_many(format: Format, files: &[std::path::PathBuf], sys: &SystemInfo, elevation: Elevation) -> Result<InstallPlan> {
    let abs: Vec<String> = files
        .iter()
        .map(|f| std::fs::canonicalize(f).unwrap_or_else(|_| f.to_path_buf()).to_string_lossy().to_string())
        .collect();
    let Some(mut argv) = native_command_many(format, &abs, sys) else { bail!("err.install_not_here") };
    if !is_root() {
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
    let display = argv.iter().map(|a| if a.contains(' ') { format!("'{a}'") } else { a.clone() }).collect::<Vec<_>>().join(" ");
    Ok(InstallPlan { argv, display })
}

/// Lance l'installation ; chaque ligne affichée est transmise à `on_line`.
/// Retourne le code de sortie.
pub fn run(plan: &InstallPlan, mut on_line: impl FnMut(String) + Send + 'static) -> Result<i32> {
    crate::vlog!("installation", "$ {}", plan.argv.join(" "));
    // Session administrateur ouverte : pas de nouveau mot de passe.
    if let Some(r) = crate::rootsession::run_elevated(&plan.argv, None, &mut on_line) {
        return r;
    }
    let mut child = Command::new(&plan.argv[0])
        .args(&plan.argv[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let mut threads = Vec::new();
    if let Some(out) = child.stdout.take() {
        let tx = tx.clone();
        threads.push(std::thread::spawn(move || {
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = tx.send(l);
            }
        }));
    }
    if let Some(err) = child.stderr.take() {
        let tx = tx.clone();
        threads.push(std::thread::spawn(move || {
            for l in BufReader::new(err).lines().map_while(Result::ok) {
                let _ = tx.send(l);
            }
        }));
    }
    drop(tx);
    for l in rx {
        crate::vlog!("installation", "{l}");
        on_line(l);
    }
    for t in threads {
        let _ = t.join();
    }
    let status = child.wait()?;
    let code = status.code().unwrap_or(-1);
    // pkexec : 126 = fenêtre fermée / refus, 127 = mot de passe incorrect.
    if plan.argv.first().map(|a| a == "pkexec").unwrap_or(false) && (code == 126 || code == 127) {
        bail!("err.install_cancelled");
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verified_files_skip_zypper_check() {
        let mut p = InstallPlan { argv: ["pkexec", "zypper", "--non-interactive", "install", "--allow-unsigned-rpm", "/tmp/a.rpm"].map(String::from).to_vec(), display: "zypper --non-interactive install --allow-unsigned-rpm /tmp/a.rpm".into() };
        trust_verified(&mut p);
        assert_eq!(p.argv[1..3], ["zypper".to_string(), "--no-gpg-checks".to_string()]);
        assert!(p.display.starts_with("zypper --no-gpg-checks install") || p.display.starts_with("zypper --no-gpg-checks --non-interactive"));
        trust_verified(&mut p);
        assert_eq!(p.argv.iter().filter(|a| *a == "--no-gpg-checks").count(), 1);
        let mut d = InstallPlan { argv: ["dnf", "install", "-y", "/tmp/a.rpm"].map(String::from).to_vec(), display: "dnf install -y /tmp/a.rpm".into() };
        trust_verified(&mut d);
        assert_eq!(d.argv.len(), 4);
    }
}
