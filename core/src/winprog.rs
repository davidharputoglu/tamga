//! Programmes Windows : un .exe (ou le dossier d'un programme) devient un installateur
//! Windows (setup.exe) ou une version portable. Le nom, la version, l'éditeur et l'icône sont
//! lus dans le programme lui-même.
//! Windows programs (an .exe or a folder) → setup.exe / portable .exe.

use crate::java::{JarChoices, WizardItem};
use crate::repos::Progress;
use crate::winpack::{Kind, Launch, Manifest, Source};
use anyhow::{bail, Context, Result};
use editpe::{ResourceEntry, ResourceEntryName};
use image::RgbaImage;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Ce que TAMGA a compris d'un programme Windows.
#[derive(Clone, Debug, Default, Serialize)]
pub struct WinProgram {
    pub title: String,
    pub id: String,
    pub version: String,
    pub publisher: String,
    /// Programmes .exe trouvés (chemins relatifs, « / »), le principal en premier.
    pub exes: Vec<String>,
    pub main_exe: String,
    /// Programme en ligne de commande (sinon : à fenêtres).
    pub console: bool,
    /// Icône (image en data URL) et si elle a été créée par TAMGA.
    pub icon: String,
    pub icon_generated: bool,
    pub file_count: usize,
    pub total_size: u64,
    pub is_dir: bool,
    /// Bibliothèques .dll à côté du programme (dossier du .exe).
    pub dll_count: usize,
}

/// Sous-système du programme : true = console (ligne de commande).
pub fn is_console(data: &[u8]) -> Option<bool> {
    if data.len() < 0x40 || &data[..2] != b"MZ" {
        return None;
    }
    let pe = u32::from_le_bytes(data[0x3c..0x40].try_into().ok()?) as usize;
    if data.get(pe..pe + 4)? != b"PE\0\0" {
        return None;
    }
    let opt = pe + 24;
    let sub = u16::from_le_bytes(data.get(opt + 68..opt + 70)?.try_into().ok()?);
    Some(sub == 3)
}

/// Plus grande icône du programme (ressources du .exe).
pub fn exe_icon(data: &[u8]) -> Option<RgbaImage> {
    let img = editpe::Image::parse(data).ok()?;
    let res = img.resource_directory()?;
    let root = res.root();
    let table = |e: Option<&ResourceEntry>| match e {
        Some(ResourceEntry::Table(t)) => Some(t.clone()),
        _ => None,
    };
    let first_data = |t: &editpe::ResourceTable| -> Option<Vec<u8>> {
        let name = (*t.entries().first()?).clone();
        match t.get(name)? {
            ResourceEntry::Data(d) => Some(d.data().to_vec()),
            ResourceEntry::Table(inner) => {
                let n = (*inner.entries().first()?).clone();
                match inner.get(n)? {
                    ResourceEntry::Data(d) => Some(d.data().to_vec()),
                    _ => None,
                }
            }
        }
    };
    let groups = table(root.get(ResourceEntryName::ID(14)))?;
    // Groupe « MAINICON » s'il existe, sinon le premier.
    let names = groups.entries();
    let gname = names.iter().find(|n| matches!(n, ResourceEntryName::Name(_)) && format!("{n:?}").to_uppercase().contains("MAINICON")).or(names.first())?;
    let group = table(groups.get((*gname).clone()))?;
    let dir = first_data(&group)?;
    if dir.len() < 6 {
        return None;
    }
    let count = u16::from_le_bytes([dir[4], dir[5]]) as usize;
    let mut best: Option<(u32, u16, u16)> = None; // (taille, bits, id)
    for i in 0..count {
        let e = dir.get(6 + i * 14..6 + i * 14 + 14)?;
        let w = if e[0] == 0 { 256 } else { e[0] as u32 };
        let bits = u16::from_le_bytes([e[6], e[7]]);
        let id = u16::from_le_bytes([e[12], e[13]]);
        if best.map(|(bw, bb, _)| (w, bits) > (bw, bb)).unwrap_or(true) {
            best = Some((w, bits, id));
        }
    }
    let (_, _, id) = best?;
    let icons = table(root.get(ResourceEntryName::ID(3)))?;
    let one = table(icons.get(ResourceEntryName::ID(id as u32)))?;
    let raw = first_data(&one)?;
    let decoded = if raw.starts_with(b"\x89PNG") {
        image::load_from_memory(&raw).ok()?
    } else {
        // Image « DIB » : on lui ajoute l'en-tête d'un fichier .ico pour la lire.
        let w = u32::from_le_bytes(raw.get(4..8)?.try_into().ok()?);
        let mut ico = vec![0u8, 0, 1, 0, 1, 0];
        ico.extend([if w >= 256 { 0 } else { w as u8 }, if w >= 256 { 0 } else { w as u8 }, 0, 0, 1, 0, 32, 0]);
        ico.extend((raw.len() as u32).to_le_bytes());
        ico.extend(22u32.to_le_bytes());
        ico.extend(&raw);
        image::load_from_memory_with_format(&ico, image::ImageFormat::Ico).ok()?
    };
    Some(decoded.to_rgba8())
}

/// Informations de version du programme : (nom, version, éditeur).
pub fn exe_version(data: &[u8]) -> (String, String, String) {
    let mut out = (String::new(), String::new(), String::new());
    let Ok(img) = editpe::Image::parse(data) else { return out };
    let Some(res) = img.resource_directory() else { return out };
    let Ok(Some(vi)) = res.get_version_info() else { return out };
    for t in &vi.strings {
        let get = |k: &str| t.strings.get(k).map(|s| s.trim().trim_end_matches('\0').trim().to_string()).filter(|s| !s.is_empty());
        if out.0.is_empty() {
            out.0 = get("ProductName").or_else(|| get("FileDescription")).unwrap_or_default();
        }
        if out.1.is_empty() {
            out.1 = get("ProductVersion").or_else(|| get("FileVersion")).unwrap_or_default();
        }
        if out.2.is_empty() {
            out.2 = get("CompanyName").unwrap_or_default();
        }
    }
    // « 1, 2, 3, 0 » ou « 1.2.3.0 » → « 1.2.3 ».
    let v = out.1.replace(", ", ".").replace(',', ".");
    let v = v.split_whitespace().next().unwrap_or("").to_string();
    out.1 = v.trim_end_matches(".0").to_string();
    if out.1.is_empty() {
        out.1 = "1.0".into();
    }
    out
}

/// Fichiers du programme : (chemin relatif « / », chemin sur le disque).
fn files_of(path: &Path) -> Result<Vec<(String, PathBuf)>> {
    if path.is_file() {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        return Ok(vec![(name, path.to_path_buf())]);
    }
    let mut out = Vec::new();
    fn walk(root: &Path, d: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<()> {
        let mut entries: Vec<_> = std::fs::read_dir(d)?.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        for e in entries {
            let p = e.path();
            let md = std::fs::symlink_metadata(&p)?;
            if md.is_dir() {
                walk(root, &p, out)?;
            } else if md.is_file() {
                let rel = p.strip_prefix(root).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                out.push((rel, p));
            }
        }
        Ok(())
    }
    walk(path, path, &mut out)?;
    Ok(out)
}

/// Examine un .exe ou le dossier d'un programme Windows.
pub fn inspect(path: &Path, main_exe: Option<&str>) -> Result<WinProgram> {
    let files = files_of(path)?;
    let mut exes: Vec<(String, u64)> = files
        .iter()
        .filter(|(r, _)| r.to_ascii_lowercase().ends_with(".exe"))
        .filter(|(r, _)| {
            let l = r.to_ascii_lowercase();
            // Pas les désinstallateurs ni les programmes de mise à jour.
            !l.contains("unins") && !l.contains("uninstall") && !l.contains("update")
        })
        .map(|(r, p)| (r.clone(), std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)))
        .collect();
    if exes.is_empty() {
        bail!("err.no_exe");
    }
    let folder = path.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    // Le principal : celui demandé, sinon celui qui porte le nom du dossier, sinon le moins
    // profond et le plus gros.
    exes.sort_by(|a, b| {
        let key = |(r, s): &(String, u64)| {
            let stem = r.rsplit('/').next().unwrap_or(r).trim_end_matches(".exe").trim_end_matches(".EXE").to_ascii_lowercase();
            (!(stem == folder || folder.starts_with(&stem)), r.matches('/').count(), u64::MAX - s)
        };
        key(a).cmp(&key(b))
    });
    let mut names: Vec<String> = exes.iter().map(|(r, _)| r.clone()).collect();
    if let Some(m) = main_exe.filter(|m| names.iter().any(|n| n == m)) {
        names.retain(|n| n != m);
        names.insert(0, m.to_string());
    }
    let main = names[0].clone();
    let main_path = files.iter().find(|(r, _)| *r == main).map(|(_, p)| p.clone()).context("err.no_exe")?;
    let data = std::fs::read(&main_path)?;
    let (pname, version, publisher) = exe_version(&data);
    let stem = main.rsplit('/').next().unwrap_or(&main).trim_end_matches(".exe").trim_end_matches(".EXE").to_string();
    let title = if pname.is_empty() { stem.clone() } else { pname };
    let (icon, generated) = match exe_icon(&data) {
        Some(i) => (crate::icons::data_url(&i), false),
        None => (crate::icons::data_url(&crate::icons::generated(&title)), true),
    };
    Ok(WinProgram {
        id: crate::java::tech_name(&title),
        title,
        version,
        publisher,
        console: is_console(&data).unwrap_or(false),
        exes: names,
        main_exe: main,
        icon,
        icon_generated: generated,
        file_count: files.len(),
        total_size: files.iter().map(|(_, p)| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)).sum(),
        is_dir: path.is_dir(),
        dll_count: path.parent().filter(|_| path.is_file()).and_then(|d| std::fs::read_dir(d).ok()).map(|rd| rd.flatten().filter(|e| e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".dll")).count()).unwrap_or(0),
    })
}

/// Fabrique un installateur (setup.exe) ou une version portable du programme Windows.
pub fn build(path: &Path, main_exe: Option<&str>, choices: &JarChoices, kind: Kind, out: &Path, progress: Progress) -> Result<crate::convert::ConvertResult> {
    let info = inspect(path, main_exe)?;
    let files = files_of(path)?;
    let title = choices.title.clone().filter(|t| !t.trim().is_empty()).unwrap_or(info.title.clone());
    let id = choices.id.clone().map(|i| crate::java::tech_name(&i)).filter(|i| !i.is_empty()).unwrap_or_else(|| crate::java::tech_name(&title));
    let version = choices.version.clone().filter(|v| !v.trim().is_empty()).unwrap_or(info.version.clone());
    let publisher = choices.publisher.clone().filter(|p| !p.trim().is_empty()).unwrap_or(info.publisher.clone());
    // Icône : l'image choisie, sinon celle du programme, sinon une icône créée par TAMGA.
    let main_path = files.iter().find(|(r, _)| *r == info.main_exe).map(|(_, p)| p.clone()).context("err.no_exe")?;
    let img = match &choices.icon_path {
        Some(p) if !p.trim().is_empty() => crate::icons::load(&std::fs::read(p).with_context(|| format!("lecture de l'icône {p}"))?)?,
        _ if choices.icon_auto => crate::icons::generated(&title),
        _ => exe_icon(&std::fs::read(&main_path)?).unwrap_or_else(|| crate::icons::generated(&title)),
    };
    let ico = crate::icons::ico(&img)?;
    let mut payload: Vec<(String, Source)> = files.into_iter().map(|(r, p)| (r, Source::File(p))).collect();
    let icon_name = format!("{id}.tamga.ico");
    payload.push((icon_name.clone(), Source::Bytes(ico.clone())));
    let license = match &choices.license_path {
        Some(p) if !p.trim().is_empty() => {
            let raw = std::fs::read(p).with_context(|| format!("lecture de la licence {p}"))?;
            let text = String::from_utf8(raw.clone()).unwrap_or_else(|_| raw.iter().map(|&b| b as char).collect());
            std::collections::BTreeMap::from([(String::new(), text)])
        }
        _ => Default::default(),
    };
    let man = Manifest {
        format: tamga_sfx::FORMAT,
        kind: Some(kind),
        id: id.clone(),
        name: title.clone(),
        version: version.clone(),
        publisher,
        url: choices.url.clone().unwrap_or_default(),
        languages: choices.win_languages.clone(),
        license,
        launch: Launch { exe: info.main_exe.replace('/', "\\"), args: vec![], console_exe: None, console: info.console },
        icon: Some(icon_name),
        desktop_shortcut: !info.console,
        start_menu: !info.console,
        ..Default::default()
    };
    std::fs::create_dir_all(out)?;
    let file = out.join(match kind {
        Kind::Portable => format!("{id}-{version}-portable.exe"),
        _ => format!("{id}-{version}-setup.exe"),
    });
    let p = progress.clone();
    let size = crate::winpack::build(&man, payload, Some(&ico), &file, &|f| {
        if f.to_ascii_lowercase().ends_with(".exe") {
            p("wizard.building", f);
        }
    })?;
    let mut warnings = Vec::new();
    if info.console {
        warnings.push("warn.win_console".to_string());
    }
    Ok(crate::convert::ConvertResult {
        path: file.to_string_lossy().to_string(),
        size,
        format: crate::model::Format::Tar,
        install_command: String::new(),
        depends: vec![],
        warnings,
        bundled: vec![],
        added: vec![],
    })
}

/// Assistant : plusieurs fichiers d'un coup (win-setup, win-portable).
pub fn build_all(path: &Path, main_exe: Option<&str>, choices: &JarChoices, targets: &[String], out: &Path, progress: Progress, mut on_item: impl FnMut(&WizardItem)) -> Result<Vec<WizardItem>> {
    let mut items = Vec::new();
    for t in targets {
        let Some(kind) = crate::java::wizard_windows(t) else { continue };
        progress("wizard.building", t);
        let r = if crate::winpack::available() { build(path, main_exe, choices, kind, out, progress.clone()) } else { Err(anyhow::anyhow!("err.win_unavailable")) };
        let item = match r {
            Ok(r) => WizardItem { target: t.clone(), result: Some(r), error: None },
            Err(e) => WizardItem { target: t.clone(), result: None, error: Some(format!("{e:#}")) },
        };
        on_item(&item);
        items.push(item);
    }
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_real_exe() {
        // Le lanceur Windows de TAMGA est un vrai programme Windows, avec icône et version.
        let stub = concat!(env!("OUT_DIR"), "/winstub.exe");
        let data = std::fs::read(stub).unwrap_or_default();
        if data.len() < 1024 {
            eprintln!("winstub absent : test sauté");
            return;
        }
        assert_eq!(is_console(&data), Some(false));
        let icon = exe_icon(&data).expect("icône");
        assert!(icon.width() >= 32);
        let (name, version, publisher) = exe_version(&data);
        assert_eq!(name, "TAMGA");
        assert_eq!(version, crate::TAMGA_VERSION);
        assert_eq!(publisher, "TAMGA");
        let d = tempfile::tempdir().unwrap();
        let app = d.path().join("MonOutil");
        std::fs::create_dir_all(app.join("data")).unwrap();
        std::fs::copy(stub, app.join("MonOutil.exe")).unwrap();
        std::fs::copy(stub, app.join("unins000.exe")).unwrap();
        std::fs::write(app.join("data/config.ini"), "x=1").unwrap();
        let info = inspect(&app, None).unwrap();
        assert_eq!(info.exes, vec!["MonOutil.exe"]);
        assert_eq!(info.file_count, 3);
        let r = build(&app, None, &JarChoices { title: Some("Mon Outil".into()), ..Default::default() }, Kind::Setup, d.path(), std::sync::Arc::new(|_: &str, _: &str| {})).unwrap();
        let m = crate::winpack::read_manifest(Path::new(&r.path)).unwrap().unwrap();
        assert_eq!(m.launch.exe, "MonOutil.exe");
        assert_eq!(m.name, "Mon Outil");
    }
}
