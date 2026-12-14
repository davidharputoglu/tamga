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

#[cfg(test)]
mod tests {
    use super::*;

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
