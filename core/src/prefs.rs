//! Paramètres de l'interface de TAMGA, gardés dans un vrai fichier (et non seulement dans le
//! navigateur intégré) : `~/.config/tamga/settings.json` sous Linux, `%APPDATA%\tamga\settings.json`
//! sous Windows. Le fichier survit aux mises à jour et aux réinstallations, et se lit à la main.
//! `TAMGA_SETTINGS` donne un autre chemin (tests).
//!
//! Interface settings stored in a real JSON file.

use anyhow::{Context, Result};
use serde_json::{Map, Value};
use std::path::PathBuf;

/// Chemin du fichier des paramètres.
pub fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("TAMGA_SETTINGS").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("tamga").join("settings.json")
}

/// Lit les paramètres (vide si le fichier n'existe pas encore ou est illisible).
pub fn read() -> Map<String, Value> {
    std::fs::read_to_string(path())
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

/// Écrit les paramètres : fichier temporaire puis renommage, pour ne jamais laisser un fichier à moitié écrit.
pub fn write(values: &Map<String, Value>) -> Result<()> {
    let p = path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
    }
    let mut text = serde_json::to_string_pretty(&Value::Object(values.clone()))?;
    text.push('\n');
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, text).with_context(|| tmp.display().to_string())?;
    std::fs::rename(&tmp, &p).with_context(|| p.display().to_string())?;
    Ok(())
}

/// Fichier des paramètres du jeu Akbuzat (Godot, dossier utilisateur « Akbuzat ») :
/// `~/.local/share/Akbuzat/settings.cfg` sous Linux, `%APPDATA%\Akbuzat\settings.cfg` sous Windows.
pub fn akbuzat_settings_path() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("TAMGA_AKBUZAT_SETTINGS").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    dirs::data_dir().map(|d| d.join("Akbuzat").join("settings.cfg"))
}

/// Mots en runes choisis dans le jeu Akbuzat (clé `rune_words` de la section `[display]`).
pub fn akbuzat_rune_words() -> Vec<String> {
    akbuzat_settings_path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| parse_akbuzat_words(&t)).unwrap_or_default()
}

/// Lit `rune_words=["TÜRK", "ALLAH", …]` dans un fichier de paramètres Godot (ConfigFile).
pub fn parse_akbuzat_words(text: &str) -> Vec<String> {
    let mut section = String::new();
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') && l.ends_with(']') {
            section = l[1..l.len() - 1].trim().to_string();
            continue;
        }
        if section != "display" {
            continue;
        }
        let Some(value) = l.strip_prefix("rune_words").map(str::trim_start).and_then(|r| r.strip_prefix('=')) else { continue };
        // Toutes les chaînes entre guillemets, avec les échappements de Godot (\" \\ \n \t).
        let mut words = Vec::new();
        let mut chars = value.chars();
        while let Some(c) = chars.next() {
            if c != '"' {
                continue;
            }
            let mut w = String::new();
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' => match chars.next() {
                        Some('n') => w.push(' '),
                        Some('t') => w.push(' '),
                        Some(o) => w.push(o),
                        None => {}
                    },
                    o => w.push(o),
                }
            }
            let w = w.trim().to_string();
            if !w.is_empty() {
                words.push(w);
            }
        }
        return words;
    }
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_from_the_akbuzat_game() {
        let cfg = "[meta]\n\nsettings_version=3\n\n[display]\n\nmode=\"windowed\"\nrune_words=[\"TÜRK\", \"ALLAH\", \"TÜRKİYE\", \"MOHAMED S.A.V.\", \"İSLAM\", \"Kül \\\"Tigin\\\"\"]\nintro=true\n\n[audio]\n\nrune_words=[\"pas ici\"]\n";
        assert_eq!(parse_akbuzat_words(cfg), vec!["TÜRK", "ALLAH", "TÜRKİYE", "MOHAMED S.A.V.", "İSLAM", "Kül \"Tigin\""]);
        assert!(parse_akbuzat_words("[display]\nmode=\"windowed\"\n").is_empty());
        assert!(parse_akbuzat_words("").is_empty());
    }

    #[test]
    fn write_then_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("sous-dossier").join("settings.json");
        // Seul test de ce module à changer TAMGA_SETTINGS.
        std::env::set_var("TAMGA_SETTINGS", &file);
        assert!(read().is_empty());
        let mut m = Map::new();
        m.insert("tamga-runes".into(), Value::String("Türk, kök, ötüken".into()));
        m.insert("tamga-lang".into(), Value::String("tr".into()));
        write(&m).unwrap();
        assert_eq!(read(), m);
        // Marque d'ordre des octets (fichier modifié avec un éditeur Windows) : acceptée.
        std::fs::write(&file, format!("\u{feff}{}", serde_json::to_string(&m).unwrap())).unwrap();
        assert_eq!(read().get("tamga-lang").and_then(|v| v.as_str()), Some("tr"));
        // Fichier abîmé : paramètres vides, pas d'erreur.
        std::fs::write(&file, "{ pas du json").unwrap();
        assert!(read().is_empty());
        std::env::remove_var("TAMGA_SETTINGS");
    }
}
