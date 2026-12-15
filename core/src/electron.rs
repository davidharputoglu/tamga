//! Programmes faits avec Electron (ou Chromium) et empaquetés par electron-builder : VS Code,
//! Discord, Freebuff… Leur paquet compte sur ses scripts d'installation pour deux choses, que TAMGA
//! refait dans le paquet lui-même quand ces scripts ne sont pas gardés (choix par défaut) :
//!  - `chrome-sandbox` (le « bac à sable » de Chromium) doit appartenir à root avec le bit setuid
//!    (droits 4755). Sans lui, sur Ubuntu 23.10 et plus récent, le programme s'arrête au démarrage ;
//!  - la commande `/usr/bin/<nom>` est un lien vers `/opt/<Nom>/<nom>`, créé par le script.
//!
//! Ils se mettent aussi à jour eux-mêmes (electron-updater) avec le type de paquet noté dans
//! `resources/package-type` (« deb », « rpm », « pacman »). Converti dans un autre format, le
//! programme essaierait d'installer un .deb sur Fedora (en demandant le mot de passe pour rien) :
//! TAMGA retire cette marque, la mise à jour intégrée est alors simplement coupée.
//!
//! Electron programs packaged by electron-builder rely on their install scripts to make
//! chrome-sandbox setuid root and to link /usr/bin/<name>; TAMGA does both in the package itself
//! when scripts are not kept. Their built-in updater installs the package type named in
//! resources/package-type: TAMGA removes that marker when the target format differs.

use crate::model::{Format, Scripts};
use crate::tree::{Entry, Tree};

/// Nom du « bac à sable » setuid de Chromium.
pub const SANDBOX: &str = "chrome-sandbox";

/// Le programme `main` (chemin dans l'arbre) est-il un programme Electron / Chromium ?
/// (son dossier contient `chrome-sandbox`).
pub fn is_chromium(tree: &Tree, main: &str) -> bool {
    let dir = crate::tree::parent(main).unwrap_or("");
    let p = if dir.is_empty() { SANDBOX.to_string() } else { format!("{dir}/{SANDBOX}") };
    tree.get(&p).map(|e| e.is_file()).unwrap_or(false)
}

/// Ligne de lanceur (sh) qui ajoute `--no-sandbox` quand le programme lancé est un programme
/// Electron. Dans une AppImage, un Snap ou un Flatpak, le bac à sable de Chromium ne peut pas
/// démarrer (pas de setuid, espaces de noms refusés) : electron-builder fait la même chose pour
/// ses propres AppImages. `prog` est une expression sh qui désigne le programme.
pub fn launcher_flag(prog: &str) -> String {
    format!(
        "# Programme Electron : le bac à sable de Chromium ne peut pas démarrer ici (celui du paquet le remplace).\n\
         if [ -e \"$(dirname \"{prog}\")/{SANDBOX}\" ]; then set -- --no-sandbox \"$@\"; fi\n"
    )
}

/// Type de paquet qu'electron-updater sait installer, pour un format de TAMGA.
fn updater_type(format: Format) -> Option<&'static str> {
    match format {
        Format::Deb => Some("deb"),
        Format::Rpm => Some("rpm"),
        Format::Arch => Some("pacman"),
        _ => None,
    }
}

/// Retouches avant l'écriture du paquet. Retourne les clés d'avertissement éventuelles.
pub fn fix(tree: &mut Tree, scripts: &Scripts, include_scripts: bool, format: Format) -> Vec<String> {
    let mut warnings = Vec::new();
    let native = matches!(format, Format::Deb | Format::Rpm | Format::Arch | Format::Slack | Format::Tar | Format::Sh | Format::Slp);
    // 1. chrome-sandbox : root, setuid (paquets installés seulement : une AppImage, un Snap ou un
    //    Flatpak ne peuvent pas avoir de programme setuid ; leur lanceur passe --no-sandbox).
    let sandboxes: Vec<String> =
        tree.entries.iter().filter(|(p, e)| e.is_file() && (p.as_str() == SANDBOX || p.ends_with(&format!("/{SANDBOX}")))).map(|(p, _)| p.clone()).collect();
    if native {
        for p in &sandboxes {
            if let Some(e) = tree.entries.get_mut(p) {
                e.mode = 0o4755;
                e.uid = 0;
                e.gid = 0;
                e.user = "root".into();
                e.group = "root".into();
                crate::vlog!("electron", "/{p} : root, droits 4755 (bac à sable de Chromium)");
            }
        }
    }
    // 2. Commandes /usr/bin créées par le script d'installation (lien vers le programme).
    if native && !include_scripts {
        if let Some(post) = &scripts.post_install {
            for (link, target) in command_links(post) {
                let l = link.trim_start_matches('/').to_string();
                let t = target.trim_start_matches('/');
                let Some(te) = tree.get(t).filter(|e| e.is_file()) else { continue };
                if tree.get(&l).is_some() {
                    continue;
                }
                let mtime = te.mtime;
                tree.insert(&l, Entry::symlink(&target, mtime));
                crate::vlog!("electron", "commande /{l} → {target} (créée par le script d'origine)");
            }
        }
    }
    // 3. Mise à jour intégrée prévue pour un autre type de paquet : coupée.
    let marks: Vec<String> = tree
        .entries
        .iter()
        .filter(|(p, e)| e.is_file() && p.ends_with("/resources/package-type"))
        .filter(|(p, _)| {
            let dir = crate::tree::parent(p).unwrap_or("");
            tree.get(&format!("{dir}/app-update.yml")).is_some()
        })
        .map(|(p, _)| p.clone())
        .collect();
    for p in marks {
        let kind = tree.read(&p).map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default();
        if kind.is_empty() || updater_type(format) == Some(kind.as_str()) {
            continue;
        }
        tree.entries.remove(&p);
        crate::vlog!("electron", "/{p} retiré : mise à jour intégrée prévue pour un paquet « {kind} »");
        warnings.push(format!("warn.electron_updater: {kind}"));
    }
    if !sandboxes.is_empty() {
        crate::vlog!("electron", "programme Electron / Chromium : {} bac(s) à sable", sandboxes.len());
    }
    warnings
}

/// Liens `/usr/bin/<nom>` qu'un script crée : `ln -s[f] <cible> /usr/bin/<nom>` et
/// `update-alternatives --install /usr/bin/<nom> <nom> <cible> <priorité>`.
/// Retourne (lien, cible), chemins absolus.
pub fn command_links(script: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in script.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        for part in line.split(|c| c == ';').flat_map(|s| s.split("||")).flat_map(|s| s.split("&&")) {
            let w = words(part);
            let pair = if let Some(i) = w.iter().position(|x| x == "ln") {
                let args: Vec<&String> = w[i + 1..].iter().filter(|a| !a.starts_with('-')).collect();
                let symbolic = w[i + 1..].iter().any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains('s')) || w.iter().any(|a| a == "--symbolic");
                match (symbolic, args.as_slice()) {
                    (true, [target, link]) => Some(((*link).clone(), (*target).clone())),
                    _ => None,
                }
            } else if let Some(i) = w.iter().position(|x| x == "--install") {
                match &w[i + 1..] {
                    [link, _name, target, ..] if w.iter().any(|x| x.ends_with("update-alternatives") || x == "alternatives") => Some((link.clone(), target.clone())),
                    _ => None,
                }
            } else {
                None
            };
            if let Some((link, target)) = pair {
                let ok_link = link.starts_with("/usr/bin/") && !link[9..].contains('/') && link.len() > 9;
                let ok_target = target.starts_with('/') && !target.contains('$') && !target.contains("..");
                if ok_link && ok_target && !out.iter().any(|(l, _)| l == &link) {
                    out.push((link, target));
                }
            }
        }
    }
    out
}

/// Découpe une commande sh simple en mots (guillemets simples et doubles, sans substitutions).
fn words(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut has = false;
    let mut quote: Option<char> = None;
    for c in s.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => cur.push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                has = true;
            }
            (None, c) if c.is_whitespace() => {
                if has || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if has || !cur.is_empty() {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::Kind;

    const POSTINST: &str = r#"#!/bin/bash
set -e
chown root:root '/opt/Freebuff/chrome-sandbox'
chmod 4755 '/opt/Freebuff/chrome-sandbox'
if type update-alternatives 2>/dev/null >&1; then
    if [ -L '/usr/bin/freebuff' ] && [ -e '/usr/bin/freebuff' ]; then
        rm '/usr/bin/freebuff'
    fi
    update-alternatives --install '/usr/bin/freebuff' 'freebuff' '/opt/Freebuff/freebuff' 100 || ln -sf '/opt/Freebuff/freebuff' '/usr/bin/freebuff'
else
    ln -sf '/opt/Freebuff/freebuff' '/usr/bin/freebuff'
fi
ln -s "$X/bin" /usr/bin/bad
ln -sf /opt/Other/other /usr/bin/other
"#;

    #[test]
    fn links() {
        let l = command_links(POSTINST);
        assert_eq!(
            l,
            vec![
                ("/usr/bin/freebuff".to_string(), "/opt/Freebuff/freebuff".to_string()),
                ("/usr/bin/other".to_string(), "/opt/Other/other".to_string()),
            ]
        );
        assert_eq!(words("ln -sf '/a b' \"/c\""), vec!["ln", "-sf", "/a b", "/c"]);
    }

    #[test]
    fn fix_tree() {
        let mut t = Tree::new().unwrap();
        t.add_file_bytes("opt/Freebuff/freebuff", b"\x7fELF", 0o755, 1).unwrap();
        t.add_file_bytes("opt/Freebuff/chrome-sandbox", b"\x7fELF", 0o755, 1).unwrap();
        t.add_file_bytes("opt/Freebuff/resources/package-type", b"deb\n", 0o644, 1).unwrap();
        t.add_file_bytes("opt/Freebuff/resources/app-update.yml", b"provider: generic\n", 0o644, 1).unwrap();
        let s = Scripts { post_install: Some(POSTINST.into()), ..Default::default() };
        // Vers .rpm, sans les scripts : setuid, lien, mise à jour intégrée coupée.
        let mut a = t.clone_shallow();
        let w = fix(&mut a, &s, false, Format::Rpm);
        assert_eq!(a.get("opt/Freebuff/chrome-sandbox").unwrap().mode, 0o4755);
        assert!(matches!(&a.get("usr/bin/freebuff").unwrap().kind, Kind::Symlink(x) if x == "/opt/Freebuff/freebuff"));
        assert!(a.get("usr/bin/other").is_none(), "cible absente du paquet : pas de lien");
        assert!(a.get("opt/Freebuff/resources/package-type").is_none());
        assert_eq!(w, vec!["warn.electron_updater: deb".to_string()]);
        // Vers .deb, avec les scripts : le script fait le lien, la marque reste.
        let mut b = t.clone_shallow();
        let w = fix(&mut b, &s, true, Format::Deb);
        assert!(b.get("usr/bin/freebuff").is_none());
        assert!(b.get("opt/Freebuff/resources/package-type").is_some());
        assert!(w.is_empty());
        // Flatpak : pas de setuid (le lanceur passe --no-sandbox).
        let mut c = t.clone_shallow();
        fix(&mut c, &s, false, Format::Flatpak);
        assert_eq!(c.get("opt/Freebuff/chrome-sandbox").unwrap().mode, 0o755);
        assert!(is_chromium(&c, "opt/Freebuff/freebuff"));
        assert!(!is_chromium(&c, "usr/bin/freebuff"));
    }
}
