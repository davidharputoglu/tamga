//! Petites différences entre Linux et Windows pour les fichiers (droits, dates, liens).
//! Small file-system differences between Unix and Windows.

use std::path::Path;

/// (date de modification, droits « unix ») d'un fichier du disque.
#[cfg(unix)]
pub fn mtime_mode(md: &std::fs::Metadata) -> (u64, u32) {
    use std::os::unix::fs::MetadataExt;
    (md.mtime().max(0) as u64, md.mode() & 0o7777)
}

/// Sous Windows il n'y a pas de droits unix : dossiers 755, fichiers 644 (755 pour les .exe,
/// .sh et scripts).
#[cfg(not(unix))]
pub fn mtime_mode(md: &std::fs::Metadata) -> (u64, u32) {
    let mtime = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    (mtime, if md.is_dir() { 0o755 } else { 0o644 })
}

/// Fixe les droits (sans effet sous Windows).
pub fn set_mode(p: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode & 0o7777));
    }
    #[cfg(not(unix))]
    {
        let _ = (p, mode);
    }
}

/// Crée un lien symbolique (sous Windows : un petit fichier texte qui indique la cible, les
/// liens demandant des droits particuliers).
pub fn symlink(target: &str, dest: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, dest)
    }
    #[cfg(not(unix))]
    {
        std::fs::write(dest, format!("lien symbolique vers / symbolic link to: {target}\n"))
    }
}
