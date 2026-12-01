//! Installateurs IzPack : des fichiers .jar qu'on lance avec « java -jar installateur.jar ».
//! Comme pour install4j, TAMGA les lance seulement avec l'accord de l'utilisateur, sans
//! fenêtre (mode « -options-system » d'IzPack 5), dans un dossier temporaire et, si possible,
//! enfermés avec bubblewrap ; le programme installé est rangé dans /opt/<nom>.
//! IzPack installers: run unattended with the user's consent, then packaged.

use crate::model::{Format, Metadata, Package};
use crate::repos::Progress;
use crate::tree::Tree;
use anyhow::{Context, Result};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Le .jar est-il un installateur IzPack ?
pub fn is_izpack(path: &Path) -> bool {
    let Ok(f) = std::fs::File::open(path) else { return false };
    let Ok(mut za) = zip::ZipArchive::new(f) else { return false };
    if let Ok(mut m) = za.by_name("META-INF/MANIFEST.MF") {
        let mut s = String::new();
        let _ = m.read_to_string(&mut s);
        if crate::java::parse_manifest(&s).get("Main-Class").map(|c| c.contains("com.izforge.izpack")).unwrap_or(false) {
            return true;
        }
    }
    let found = za.file_names().any(|n| n.starts_with("com/izforge/izpack/installer/"));
    found
}

/// Petit lecteur de « sérialisation Java » : juste assez pour lire les textes de premier
/// niveau du fichier resources/info (nom, version, site du programme).
struct Rd<'a> {
    d: &'a [u8],
    i: usize,
}

impl Rd<'_> {
    fn bytes(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.d.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        self.bytes(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.bytes(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }
    fn utf(&mut self) -> Option<String> {
        let n = self.u16()? as usize;
        self.bytes(n).map(|b| String::from_utf8_lossy(b).to_string())
    }
}

/// Textes du premier objet sérialisé (« appName » → « Mon Programme »…).
pub fn info_strings(data: &[u8]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut r = Rd { d: data, i: 0 };
    let _ = (|| -> Option<()> {
        if r.u16()? != 0xACED {
            return None;
        }
        r.u16()?;
        if r.u8()? != 0x73 || r.u8()? != 0x72 {
            return None;
        }
        r.utf()?;
        r.bytes(8)?;
        r.u8()?;
        let n = r.u16()? as usize;
        let mut fields: Vec<(u8, String)> = Vec::new();
        for _ in 0..n {
            let t = r.u8()?;
            let name = r.utf()?;
            if t == b'L' || t == b'[' {
                match r.u8()? {
                    0x74 => {
                        r.utf()?;
                    }
                    0x71 => {
                        r.bytes(4)?;
                    }
                    _ => return None,
                }
            }
            fields.push((t, name));
        }
        if r.u8()? != 0x78 || r.u8()? != 0x70 {
            return None;
        }
        for (t, name) in fields {
            match t {
                b'B' | b'Z' => {
                    r.bytes(1)?;
                }
                b'C' | b'S' => {
                    r.bytes(2)?;
                }
                b'I' | b'F' => {
                    r.bytes(4)?;
                }
                b'J' | b'D' => {
                    r.bytes(8)?;
                }
                _ => match r.u8()? {
                    0x74 => {
                        let v = r.utf()?;
                        out.insert(name, v);
                    }
                    0x70 => {}
                    0x71 => {
                        r.bytes(4)?;
                    }
                    // Objet plus complexe (liste d'auteurs…) : on s'arrête là.
                    _ => return None,
                },
            }
        }
        Some(())
    })();
    out
}

/// « MonProgramme-installer-2.4.1.jar » → (« MonProgramme », « 2.4.1 »).
fn name_from_file(stem: &str) -> (String, Option<String>) {
    let s = stem.trim_end_matches(".jar");
    let s = s.replace("-izpack-installer", "").replace("_installer", "").replace("-installer", "").replace("-install", "");
    let parts: Vec<&str> = s.split(['-', '_']).collect();
    if let Some(pos) = parts.iter().position(|p| p.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)) {
        if pos > 0 {
            return (parts[..pos].join("-"), Some(parts[pos..].join(".")));
        }
    }
    (s.to_string(), None)
}

/// Java pour lancer l'installateur : celui de l'ordinateur, sinon Eclipse Temurin téléchargé.
fn find_java(run: &crate::foreign::Run, progress: Progress) -> Result<String> {
    let works = |j: &str| Command::new(j).arg("-version").output().map(|o| o.status.success()).unwrap_or(false);
    if let Some(h) = std::env::var_os("JAVA_HOME") {
        let j = PathBuf::from(h).join("bin/java");
        if works(&j.to_string_lossy()) {
            return Ok(j.to_string_lossy().to_string());
        }
    }
    if works("java") {
        return Ok("java".into());
    }
    crate::vlog!("izpack", "pas de Java sur cet ordinateur : téléchargement d'Eclipse Temurin");
    let machine = crate::version::canonical_arch(std::env::consts::ARCH);
    let rt = crate::java::fetch_runtime(8, &machine, "linux", progress).map_err(|_| anyhow::anyhow!("err.izpack_no_java"))?;
    let dir = run.tmp.path().join("java");
    std::fs::create_dir_all(&dir)?;
    let f = std::fs::File::open(&rt.archive)?;
    tar::Archive::new(crate::compress::auto_decoder(f)?).unpack(&dir).context("extraction de Java")?;
    let java = std::fs::read_dir(&dir)?.flatten().map(|e| e.path().join("bin/java")).find(|p| p.exists()).ok_or_else(|| anyhow::anyhow!("err.izpack_no_java"))?;
    Ok(java.to_string_lossy().to_string())
}

/// Lance l'installateur IzPack sans fenêtre et transforme le résultat en paquet.
pub fn read(path: &Path, progress: Progress) -> Result<Package> {
    let run = crate::foreign::Run::new("tamga-izpack-")?;
    progress("install4j.running", &path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    let java = find_java(&run, progress.clone())?;
    crate::vlog!("izpack", "lancement silencieux : {java} -DINSTALL_PATH={} -jar {} -options-system — {}", run.app.display(), path.display(), run.sandbox.describe());
    let pre = vec![
        format!("-DINSTALL_PATH={}", run.app.display()),
        format!("-Duser.home={}", run.home.display()),
        format!("-Djava.io.tmpdir={}", run.ttmp.display()),
        "-Djava.awt.headless=true".to_string(),
        "-jar".to_string(),
    ];
    let mut cmd = run.command(&java, &pre, path, "setup.jar")?;
    cmd.arg("-options-system");
    run.execute(cmd, "izpack")?;

    // Nom, version, site : resources/info du .jar, sinon le nom du fichier.
    let info = (|| -> Option<HashMap<String, String>> {
        let f = std::fs::File::open(path).ok()?;
        let mut za = zip::ZipArchive::new(f).ok()?;
        let mut e = za.by_name("resources/info").ok()?;
        let mut d = Vec::new();
        e.read_to_end(&mut d).ok()?;
        Some(info_strings(&d))
    })()
    .unwrap_or_default();
    let stem = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let (fname, fver) = name_from_file(&stem);
    let pick = |k: &str| info.get(k).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.contains("${"));
    let title = pick("appName").unwrap_or(fname);
    let version = pick("appVersion").or(fver).unwrap_or_else(|| "1.0".into());
    let url = pick("appURL").unwrap_or_default();
    let id = crate::java::tech_name(&title);
    let dest = format!("opt/{id}");
    let app_s = run.app.to_string_lossy().to_string();

    let mut tree = Tree::new()?;
    let mut warnings = vec!["warn.izpack_ran".to_string(), run.sandbox.warning().to_string()];
    crate::foreign::walk(&run.app, &run.app, &mut tree, &dest, &app_s)?;
    // Désinstallateur d'IzPack et son journal : c'est le gestionnaire de paquets qui désinstalle.
    let removed: Vec<String> = tree
        .entries
        .keys()
        .filter(|k| *k == &format!("{dest}/Uninstaller") || k.starts_with(&format!("{dest}/Uninstaller/")) || *k == &format!("{dest}/.installationinformation"))
        .cloned()
        .collect();
    if !removed.is_empty() {
        warnings.push("warn.izpack_uninstaller".into());
    }
    for k in removed {
        tree.entries.remove(&k);
    }
    let launchers = crate::foreign::add_launchers(&mut tree, &dest);
    let n = crate::foreign::add_menu_entries(&mut tree, &run, &dest, &id)?;
    if launchers.is_empty() {
        warnings.push("warn.install4j_no_launcher".into());
    }
    let elf = crate::elf::scan(&tree);
    let meta = Metadata {
        name: id.clone(),
        version,
        release: "1".into(),
        arch: elf.machine.clone().unwrap_or_else(|| "noarch".into()),
        summary: format!("{title} (IzPack)"),
        description: format!("{title}.\nInstalled by its IzPack installer and packaged by TAMGA from {stem}."),
        url,
        section: "java".into(),
        ..Default::default()
    };
    let mut pkg = Package { meta, tree, format: Format::Tar, warnings };
    crate::foreign::java_info(&mut pkg, &dest, &title);
    crate::vlog!("izpack", "paquet {} {} : {} fichiers, {} commande(s), {} entrée(s) de menu", pkg.meta.name, pkg.meta.version, pkg.tree.file_count(), launchers.len(), n);
    Ok(pkg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serialized_info() {
        // Objet « Info » minimal : un booléen, puis appName, appURL (nul) et appVersion.
        let mut d: Vec<u8> = vec![0xAC, 0xED, 0x00, 0x05, 0x73, 0x72];
        let s = |d: &mut Vec<u8>, t: &str| {
            d.extend((t.len() as u16).to_be_bytes());
            d.extend(t.as_bytes());
        };
        s(&mut d, "com.izforge.izpack.api.data.Info");
        d.extend([0u8; 8]);
        d.push(0x02);
        d.extend(4u16.to_be_bytes());
        d.push(b'Z');
        s(&mut d, "jdkRequired");
        for f in ["appName", "appURL", "appVersion"] {
            d.push(b'L');
            s(&mut d, f);
            d.push(0x74);
            s(&mut d, "Ljava/lang/String;");
        }
        d.extend([0x78, 0x70, 0x00]);
        d.push(0x74);
        s(&mut d, "Mon Programme");
        d.push(0x70);
        d.push(0x74);
        s(&mut d, "3.2.1");
        let m = info_strings(&d);
        assert_eq!(m.get("appName").map(String::as_str), Some("Mon Programme"));
        assert_eq!(m.get("appVersion").map(String::as_str), Some("3.2.1"));
        assert!(!m.contains_key("appURL"));
        assert_eq!(name_from_file("verapdf-izpack-installer-1.30.2.jar"), ("verapdf".to_string(), Some("1.30.2".to_string())));
        assert_eq!(name_from_file("squirrel-sql-4.7.1-standard.jar").0, "squirrel-sql");
    }
}
