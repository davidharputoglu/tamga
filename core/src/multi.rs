//! Installer plusieurs paquets d'un coup (par exemple le dossier DEBS de LibreOffice).
//! Install several packages at once (for example LibreOffice's DEBS folder).
//!
//! On donne des fichiers, des dossiers ou une archive (.tar.gz, .zip) : TAMGA y trouve les
//! paquets, convertit au besoin ceux qui ne sont pas au format du système, puis les installe
//! tous ensemble avec une seule commande du gestionnaire de paquets (apt, dnf, zypper, pacman),
//! qui s'occupe lui-même de l'ordre et des dépendances entre eux.

use crate::convert::{self, ConvertOptions};
use crate::deps::TargetDistro;
use crate::detect::{self, Detected};
use crate::distro::SystemInfo;
use crate::model::Format;
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::io::BufReader;
use std::path::{Path, PathBuf};

/// Un paquet trouvé.
#[derive(Clone, Debug, Serialize)]
pub struct Found {
    pub path: String,
    pub file_name: String,
    pub name: String,
    pub version: String,
    pub arch: String,
    pub format: Format,
    pub size: u64,
    /// Doit d'abord être converti au format du système.
    pub convert: bool,
}

/// Résultat de la recherche des paquets.
#[derive(Debug, Serialize)]
pub struct Gathered {
    pub items: Vec<Found>,
    /// Format installable sur ce système (celui de son gestionnaire de paquets).
    pub target: Option<Format>,
    /// Fichiers ignorés (pas des paquets).
    pub skipped: Vec<String>,
    /// Dossier temporaire (archives décompressées, paquets convertis) : gardé tant que `Gathered` vit.
    #[serde(skip)]
    pub temp: Option<tempfile::TempDir>,
}

const PKG_EXTS: &[&str] = &[".deb", ".rpm", ".pkg.tar.zst", ".pkg.tar.xz", ".pkg.tar.gz", ".txz", ".tgz", ".sh"];

fn looks_like_package(name: &str) -> bool {
    let n = name.to_lowercase();
    PKG_EXTS.iter().any(|e| n.ends_with(e)) && !n.ends_with(".src.rpm")
}

/// Format natif du système (le premier format installable parmi deb, rpm, Arch).
pub fn system_format(sys: &SystemInfo) -> Option<Format> {
    let ok = crate::install::installable_formats(sys);
    [Format::Deb, Format::Rpm, Format::Arch, Format::Slack].into_iter().find(|f| ok.contains(f))
}

/// Extrait d'une archive tar (compressée) ou zip les fichiers qui ressemblent à des paquets.
/// Retourne les chemins extraits (aucun : ce n'est pas une archive de paquets).
fn extract_packages(archive: &Path, dest: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    let name = archive.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if name.ends_with(".zip") {
        let mut z = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
        for i in 0..z.len() {
            let mut f = z.by_index(i)?;
            let Some(base) = f.enclosed_name().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())) else { continue };
            if f.is_dir() || !looks_like_package(&base) {
                continue;
            }
            let target = unique(dest, &base);
            std::io::copy(&mut f, &mut std::fs::File::create(&target)?)?;
            out.push(target);
        }
        return Ok(out);
    }
    let dec = crate::compress::auto_decoder(BufReader::new(std::fs::File::open(archive)?))?;
    let mut ar = tar::Archive::new(dec);
    for e in ar.entries()? {
        let mut e = e?;
        if !e.header().entry_type().is_file() {
            continue;
        }
        let p = e.path()?.to_path_buf();
        let Some(base) = p.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
        if !looks_like_package(&base) {
            continue;
        }
        let target = unique(dest, &base);
        std::io::copy(&mut e, &mut std::fs::File::create(&target)?)?;
        out.push(target);
    }
    Ok(out)
}

fn unique(dir: &Path, base: &str) -> PathBuf {
    let mut p = dir.join(base);
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{n}-{base}"));
        n += 1;
    }
    p
}

/// Une archive tar qui contient des paquets (et n'est donc pas elle-même un paquet tar).
fn tar_has_packages(path: &Path) -> bool {
    let Ok(f) = std::fs::File::open(path) else { return false };
    let Ok(dec) = crate::compress::auto_decoder(BufReader::new(f)) else { return false };
    let mut ar = tar::Archive::new(dec);
    let Ok(entries) = ar.entries() else { return false };
    for e in entries.take(5000) {
        let Ok(e) = e else { return false };
        let p = String::from_utf8_lossy(&e.path_bytes()).to_string();
        if looks_like_package(p.rsplit('/').next().unwrap_or(&p)) {
            return true;
        }
    }
    false
}

fn zip_has_packages(path: &Path) -> bool {
    let Ok(f) = std::fs::File::open(path) else { return false };
    let Ok(mut z) = zip::ZipArchive::new(f) else { return false };
    (0..z.len()).any(|i| z.by_index(i).map(|f| looks_like_package(f.name().rsplit('/').next().unwrap_or(""))).unwrap_or(false))
}

/// Nom, version, architecture : lecture rapide pour .deb et .rpm, complète pour les autres.
fn describe(path: &Path, format: Format) -> Result<(String, String, String)> {
    match format {
        Format::Deb => {
            let f = crate::deb::read_control(path)?;
            let get = |k: &str| f.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.clone()).unwrap_or_default();
            Ok((get("Package"), get("Version"), crate::version::canonical_arch(&get("Architecture"))))
        }
        Format::Rpm => {
            let (n, v, r, a) = crate::rpm::read_nevra(path)?;
            Ok((n, format!("{v}-{r}"), a))
        }
        _ => {
            let p = convert::load(path)?;
            let m = &p.meta;
            Ok((m.name.clone(), if m.release.is_empty() { m.version.clone() } else { format!("{}-{}", m.version, m.release) }, m.arch.clone()))
        }
    }
}

fn add_file(path: &Path, g: &mut Gathered, temp: &Path, depth: usize) -> Result<()> {
    // Une AppImage donnée telle quelle (logiciel suivi qui ne publie que ça…) : convertie et installée
    // comme les autres paquets.
    let detected = match detect::detect(path) {
        Detected::AppImage => Detected::Package(Format::AppImage),
        d => d,
    };
    match detected {
        Detected::Package(Format::Tar) | Detected::Archive if depth == 0 => {
            // Archive de paquets (LibreOffice_…_deb.tar.gz…) : on en sort les paquets.
            let is_zip = path.extension().map(|e| e.eq_ignore_ascii_case("zip")).unwrap_or(false);
            if (is_zip && zip_has_packages(path)) || (!is_zip && tar_has_packages(path)) {
                let dir = tempfile::Builder::new().prefix("archive-").tempdir_in(temp)?.keep();
                for p in extract_packages(path, &dir)? {
                    add_file(&p, g, temp, depth + 1)?;
                }
            } else {
                g.skipped.push(path.display().to_string());
            }
        }
        Detected::Package(f) if f != Format::Tar && f != Format::Solaris => {
            let (name, version, arch) = describe(path, f).unwrap_or_else(|_| (path.file_name().unwrap_or_default().to_string_lossy().into_owned(), String::new(), String::new()));
            g.items.push(Found {
                path: path.display().to_string(),
                file_name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                name,
                version,
                arch,
                format: f,
                size: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
                convert: g.target.map(|t| t != f).unwrap_or(false),
            });
        }
        _ => g.skipped.push(path.display().to_string()),
    }
    Ok(())
}

/// Cherche les paquets dans des fichiers, des dossiers (sous-dossiers compris) ou des archives.
pub fn gather(inputs: &[PathBuf], sys: &SystemInfo) -> Result<Gathered> {
    let temp = tempfile::Builder::new().prefix("tamga-multi-").tempdir()?;
    let mut g = Gathered { items: Vec::new(), target: system_format(sys), skipped: Vec::new(), temp: None };
    for input in inputs {
        if input.is_dir() {
            let mut files = Vec::new();
            walk(input, &mut files, 0);
            files.sort();
            for f in files {
                add_file(&f, &mut g, temp.path(), 1)?;
            }
        } else if input.is_file() {
            add_file(input, &mut g, temp.path(), 0)?;
        } else {
            g.skipped.push(input.display().to_string());
        }
    }
    // Un même paquet donné deux fois : une seule fois.
    let mut seen = std::collections::HashSet::new();
    g.items.retain(|i| seen.insert((i.name.clone(), i.version.clone(), i.arch.clone(), i.format)));
    g.temp = Some(temp);
    Ok(g)
}

/// Fichiers de paquets d'un dossier et de ses sous-dossiers (3 niveaux).
fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth < 3 {
                walk(&p, out, depth + 1);
            }
        } else if looks_like_package(&e.file_name().to_string_lossy()) {
            out.push(p);
        }
    }
}

/// Convertit au format du système les paquets qui ne le sont pas. Retourne les fichiers à installer.
pub fn prepare(g: &Gathered, sys: &SystemInfo, progress: &dyn Fn(&str, &str)) -> Result<Vec<PathBuf>> {
    let Some(target) = g.target else { bail!("err.install_not_here") };
    if g.items.is_empty() {
        bail!("err.multi_none");
    }
    let out_dir = g.temp.as_ref().map(|t| t.path().join("converted")).context("dossier temporaire")?;
    std::fs::create_dir_all(&out_dir)?;
    let mut files = Vec::new();
    for it in &g.items {
        if !it.convert {
            files.push(PathBuf::from(&it.path));
            continue;
        }
        progress("multi.converting", &it.file_name);
        let pkg = convert::load(Path::new(&it.path))?;
        let (_, elf) = convert::analyze(&pkg, Path::new(&it.path));
        let opts = ConvertOptions {
            format: target,
            distro: TargetDistro::ThisSystem,
            meta: Default::default(),
            deps: None,
            include_scripts: false,
            usrmerge: true,
            // Les bibliothèques pas encore installées sur cet ordinateur sont cherchées dans les dépôts
            // de la distribution, pour que le paquet les demande (sinon le programme ne démarrerait pas).
            online: true,
            output: out_dir.clone(),
            compression: None,
            bundle: false,
            bundled: None,
            fixperms: false,
            as_folder: false,
            java_bundle: false,
            snap_strict: false,
            repair: false,
        };
        let r = convert::convert(&pkg, &elf, &opts, sys).with_context(|| it.file_name.clone())?;
        files.push(PathBuf::from(r.path));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_names() {
        assert!(looks_like_package("libreoffice25.8-calc_25.8.1.1-1_amd64.deb"));
        assert!(looks_like_package("x.pkg.tar.zst"));
        assert!(!looks_like_package("readme.txt"));
        assert!(!looks_like_package("foo.src.rpm"));
    }
}
