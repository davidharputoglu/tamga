//! Installateurs créés par install4j (fichiers .sh / .run de nombreux programmes Java).
//! Leur contenu est compressé dans le format propre à install4j : la seule façon de le
//! récupérer est de lancer l'installateur en mode silencieux (« -q »), ce que TAMGA fait
//! uniquement avec l'accord de l'utilisateur (réglage dans « Paramètres »), dans un dossier
//! temporaire, sans droits administrateur et avec un dossier personnel temporaire — et, si
//! bubblewrap est installé, enfermé (système en lecture seule, sans Internet ni fichiers personnels).
//! install4j installers: run unattended in a sandbox-like temporary directory, then packaged.

use crate::model::{Format, Metadata, Package};
use crate::repos::Progress;
use crate::tree::Tree;
use anyhow::Result;
use std::path::Path;

/// Le début du fichier ressemble-t-il à un installateur install4j ?
pub fn is_install4j(head: &[u8]) -> bool {
    let has = |m: &[u8]| head.windows(m.len()).any(|w| w == m);
    has(b"INSTALL4J_JAVA_HOME_OVERRIDE") || has(b"INSTALL4J_ADD_VM_PARAMS") || (has(b"install4j") && has(b"sfx_dir_name"))
}

/// Attribut XML `name="valeur"` cherché dans un texte (fichier i4jparams.conf).
fn xml_attr(text: &str, name: &str) -> Option<String> {
    let key = format!("{name}=\"");
    let i = text.find(&key)? + key.len();
    let j = text[i..].find('"')? + i;
    let v = text[i..j].replace("&amp;", "&").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">");
    (!v.trim().is_empty()).then_some(v)
}

/// « MonProgramme_unix_2_4_1.sh » → (« MonProgramme », « 2.4.1 »).
fn name_from_file(stem: &str) -> (String, Option<String>) {
    let s = stem.trim_end_matches(".sh").trim_end_matches(".run");
    for marker in ["_unix_", "_linux_", "_linux-x64_", "_linux-aarch64_", "-linux-", "_Linux_"] {
        if let Some(i) = s.find(marker) {
            let ver = s[i + marker.len()..].replace('_', ".");
            let ver = ver.trim_matches('.').to_string();
            return (s[..i].to_string(), (!ver.is_empty() && ver.chars().next().unwrap().is_ascii_digit()).then_some(ver));
        }
    }
    (s.to_string(), None)
}

/// Lance l'installateur en mode silencieux et transforme le résultat en paquet
/// (/opt/<nom>, commandes dans /usr/bin, entrées de menu).
pub fn read(path: &Path, progress: Progress) -> Result<Package> {
    let run = crate::foreign::Run::new("tamga-install4j-")?;
    progress("install4j.running", &path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    crate::vlog!("install4j", "lancement silencieux : sh {} -q -overwrite -dir {} (HOME={}) — {}", path.display(), run.app.display(), run.home.display(), run.sandbox.describe());
    let mut cmd = run.command("sh", &[], path, "setup.sh")?;
    cmd.args(["-q", "-overwrite", "-dir"]).arg(&run.app);
    run.execute(cmd, "install4j")?;

    // Nom, version, éditeur.
    let app = &run.app;
    let params = std::fs::read_to_string(app.join(".install4j/i4jparams.conf")).unwrap_or_default();
    let stem = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let (fname, fver) = name_from_file(&stem);
    let title = xml_attr(&params, "applicationName").unwrap_or(fname);
    let version = xml_attr(&params, "applicationVersion").or(fver).unwrap_or_else(|| "1.0".into());
    let publisher = xml_attr(&params, "publisherName").unwrap_or_default();
    let url = xml_attr(&params, "publisherURL").unwrap_or_default();
    let id = crate::java::tech_name(&title);
    let dest = format!("opt/{id}");
    let app_s = app.to_string_lossy().to_string();

    // Fichiers installés → /opt/<nom>, avec le chemin temporaire remplacé dans les petits textes.
    let mut tree = Tree::new()?;
    let mut warnings = vec!["warn.install4j_ran".to_string(), run.sandbox.warning().to_string()];
    crate::foreign::walk(app, app, &mut tree, &dest, &app_s)?;
    // Le désinstallateur d'install4j supprimerait des fichiers dans le dos du gestionnaire de paquets.
    for un in ["uninstall", "Uninstall"] {
        if tree.entries.remove(&format!("{dest}/{un}")).is_some() {
            warnings.push("warn.install4j_uninstaller".into());
        }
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
        summary: format!("{title} (install4j)"),
        description: format!(
            "{title}{}.\nInstalled by its install4j installer and packaged by TAMGA from {stem}.",
            if publisher.is_empty() { String::new() } else { format!(", by {publisher}") }
        ),
        url,
        section: "java".into(),
        ..Default::default()
    };
    let mut pkg = Package { meta, tree, format: Format::Tar, warnings };
    // Sans son propre Java, le programme a besoin de celui du système (ou d'un Java inclus).
    crate::foreign::java_info(&mut pkg, &dest, &title);
    crate::vlog!("install4j", "paquet {} {} : {} fichiers, {} commande(s), {} entrée(s) de menu", pkg.meta.name, pkg.meta.version, pkg.tree.file_count(), launchers.len(), n);
    Ok(pkg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_and_names() {
        assert!(is_install4j(b"#!/bin/sh\n\n# Uncomment the following line to override the JVM search sequence\n# INSTALL4J_JAVA_HOME_OVERRIDE=\n"));
        assert!(!is_install4j(b"#!/bin/sh\necho hello\n"));
        assert_eq!(name_from_file("MyApp_unix_2_4_1.sh"), ("MyApp".to_string(), Some("2.4.1".to_string())));
        assert_eq!(name_from_file("tool.sh"), ("tool".to_string(), None));
        let conf = r#"<config><general applicationName="Mon &amp; App" applicationVersion="3.1" publisherName="ACME"/></config>"#;
        assert_eq!(xml_attr(conf, "applicationName").as_deref(), Some("Mon & App"));
        assert_eq!(xml_attr(conf, "applicationVersion").as_deref(), Some("3.1"));
        assert_eq!(xml_attr(conf, "publisherURL"), None);
    }
}
