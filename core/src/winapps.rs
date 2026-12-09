//! Windows : programmes installés sur l'ordinateur (la liste « Applications » des paramètres).
//! Windows: installed programs (the "Apps" list in Settings).
//!
//! TAMGA lit les clés « Uninstall » du registre (pour tous les utilisateurs, programmes 32 bits,
//! et utilisateur actuel) avec PowerShell : nom, version, éditeur, dossier, icône. On choisit un
//! programme : l'assistant Windows s'ouvre sur son dossier, pour en faire un setup.exe et une
//! version portable. Seuls les fichiers du dossier sont repris (pas le registre, les services
//! ni les pilotes que l'installateur d'origine aurait ajoutés).

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Un programme installé.
#[derive(Clone, Debug, Serialize)]
pub struct WinApp {
    pub id: String,
    pub name: String,
    pub version: String,
    pub publisher: String,
    /// Dossier du programme (vide : inconnu, le programme ne peut pas être repris).
    pub location: String,
    /// Programme principal, relatif au dossier (d'après l'icône déclarée).
    pub main_exe: Option<String>,
    /// Taille estimée, en octets.
    pub size: u64,
}

#[derive(Deserialize, Default)]
struct Raw {
    #[serde(default)]
    key: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    publisher: String,
    #[serde(default)]
    location: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    system: i64,
    #[serde(default)]
    parent: String,
    #[serde(default)]
    release: String,
    #[serde(default)]
    size: i64,
    #[serde(default)]
    uninstall: String,
}

const SCRIPT: &str = r#"$ErrorActionPreference='SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$keys = @(
  @('HKLM', 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*'),
  @('HKLM32', 'HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall\*'),
  @('HKCU', 'HKCU:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\*')
)
$out = foreach ($k in $keys) {
  Get-ItemProperty $k[1] | Where-Object { $_.DisplayName } | ForEach-Object {
    [pscustomobject]@{
      key = $k[0] + '\' + $_.PSChildName; name = [string]$_.DisplayName; version = [string]$_.DisplayVersion
      publisher = [string]$_.Publisher; location = [string]$_.InstallLocation; icon = [string]$_.DisplayIcon
      system = [int64]$_.SystemComponent; parent = [string]$_.ParentKeyName; release = [string]$_.ReleaseType
      size = [int64]$_.EstimatedSize; uninstall = [string]$_.UninstallString
    }
  }
}
ConvertTo-Json -InputObject @($out) -Compress -Depth 2
"#;

/// Chemin d'un .exe dans une valeur du registre : « "C:\x\a.exe",0 » → « C:\x\a.exe ».
fn exe_in(value: &str) -> Option<String> {
    let v = value.trim();
    let v = if let Some(rest) = v.strip_prefix('"') { rest.split('"').next().unwrap_or("") } else { v.split(',').next().unwrap_or("") };
    let v = v.trim();
    if v.to_ascii_lowercase().ends_with(".exe") { Some(v.to_string()) } else { None }
}

fn parent_dir(p: &str) -> String {
    p.trim_end_matches(['\\', '/']).rsplit_once(['\\', '/']).map(|(d, _)| d.to_string()).unwrap_or_default()
}

/// Transforme les lignes du registre en programmes (sans les mises à jour ni les composants système).
pub fn from_json(text: &str, dir_exists: &dyn Fn(&str) -> bool) -> Vec<WinApp> {
    let raw: Vec<Raw> = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
    let mut out: Vec<WinApp> = Vec::new();
    for r in raw {
        let rel = r.release.to_ascii_lowercase();
        if r.system == 1 || !r.parent.is_empty() || rel.contains("update") || rel.contains("hotfix") || r.name.trim().is_empty() {
            continue;
        }
        let icon_exe = exe_in(&r.icon);
        let mut loc = r.location.trim().trim_matches('"').trim_end_matches(['\\', '/']).to_string();
        if loc.is_empty() || !dir_exists(&loc) {
            loc = icon_exe.as_deref().map(parent_dir).filter(|d| dir_exists(d)).unwrap_or_default();
        }
        if loc.is_empty() {
            loc = exe_in(&r.uninstall).as_deref().map(parent_dir).filter(|d| dir_exists(d)).unwrap_or_default();
        }
        // Dossiers de Windows lui-même : jamais.
        let low = loc.to_ascii_lowercase();
        if low.starts_with("c:\\windows") {
            loc.clear();
        }
        let main_exe = icon_exe.and_then(|e| {
            let el = e.to_ascii_lowercase();
            let pre = format!("{}\\", loc.to_ascii_lowercase());
            if !loc.is_empty() && el.starts_with(&pre) && !el.contains("unins") {
                Some(e[pre.len()..].replace('\\', "/"))
            } else {
                None
            }
        });
        if out.iter().any(|a| a.name == r.name && a.version == r.version) {
            continue;
        }
        out.push(WinApp {
            id: r.key,
            name: r.name.trim().to_string(),
            version: r.version.trim().to_string(),
            publisher: r.publisher.trim().to_string(),
            location: loc,
            main_exe,
            size: (r.size.max(0) as u64) * 1024,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// Programmes installés sur cet ordinateur Windows.
pub fn list() -> Result<Vec<WinApp>> {
    if !cfg!(windows) {
        bail!("err.win_only");
    }
    let mut cmd = std::process::Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", SCRIPT]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // pas de fenêtre de console
    }
    let out = cmd.output()?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(from_json(&text, &|d| Path::new(d).is_dir()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_lines() {
        let json = r#"[
          {"key":"HKLM\\7-Zip","name":"7-Zip 24.08 (x64)","version":"24.08","publisher":"Igor Pavlov","location":"C:\\Program Files\\7-Zip\\","icon":"C:\\Program Files\\7-Zip\\7zFM.exe","system":0,"parent":"","release":"","size":5800,"uninstall":"\"C:\\Program Files\\7-Zip\\Uninstall.exe\""},
          {"key":"HKLM\\Jeu","name":"Jeu","version":"1.0","publisher":"","location":"","icon":"\"C:\\Jeux\\Jeu\\jeu.exe\",0","system":0,"parent":"","release":"","size":0,"uninstall":""},
          {"key":"HKLM\\KB1","name":"Mise à jour","version":"","publisher":"","location":"","icon":"","system":0,"parent":"Office","release":"Update","size":0,"uninstall":""},
          {"key":"HKLM\\Sys","name":"Composant","version":"","publisher":"","location":"C:\\Windows\\x","icon":"","system":1,"parent":"","release":"","size":0,"uninstall":""}
        ]"#;
        let dirs = ["C:\\Program Files\\7-Zip", "C:\\Jeux\\Jeu"];
        let v = from_json(json, &|d| dirs.contains(&d));
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].name, "7-Zip 24.08 (x64)");
        assert_eq!(v[0].location, "C:\\Program Files\\7-Zip");
        assert_eq!(v[0].main_exe.as_deref(), Some("7zFM.exe"));
        assert_eq!(v[0].size, 5800 * 1024);
        assert_eq!(v[1].location, "C:\\Jeux\\Jeu");
        assert_eq!(v[1].main_exe.as_deref(), Some("jeu.exe"));
        assert!(from_json("", &|_| true).is_empty());
    }
}
