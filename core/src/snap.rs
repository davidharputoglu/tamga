//! Snap : lecture (sans l'installer) et création.
//! Snap: reading (without installing it) and writing.
//!
//! Un .snap est un système de fichiers SquashFS : le contenu de l'application, plus `meta/snap.yaml`
//! (nom, version, applications…) et `meta/gui/` (entrée de menu, icône).
//!  - Écriture : TAMGA y range le paquet tel quel (usr/bin/…), ajoute les bibliothèques qui ne sont
//!    pas sûres d'être présentes partout (prises sur cet ordinateur, comme pour une AppImage) et un
//!    lanceur. Le Snap est « classique » (confinement classic) : comme une AppImage, le programme voit
//!    le vrai système, ce qui marche pour n'importe quel programme converti. Il s'installe avec
//!    `sudo snap install --dangerous --classic ./x.snap` (pas signé par le Snap Store).
//!  - Lecture : le contenu va dans /opt/<nom>, avec une commande par application et l'entrée de menu.
//!    Un Snap fait par TAMGA retrouve ses chemins d'origine (/usr/…).

use crate::appimage::{add_host_libs, desktop_and_icon, desktop_fields, main_program, multiarch, write_squashfs};
use crate::model::{Format, Metadata, Package};
use crate::tree::{Entry, Tree};
use anyhow::{bail, Result};
use backhand::{FilesystemReader, InnerNode};
use std::collections::BTreeMap;
use std::io::{BufReader, Read};
use std::path::Path;

/// Lanceur ajouté par TAMGA à la racine du Snap (sa présence dit aussi « fait par TAMGA »).
const LAUNCHER: &str = "tamga-launch";
/// Bibliothèques ajoutées par TAMGA.
const LIBS: &str = "usr/lib/tamga";

/* ------------------------------------------------------------------ noms */

/// Nom d'architecture des Snaps (« amd64 », « arm64 »…).
pub fn snap_arch(arch: &str) -> Option<&'static str> {
    Some(match crate::version::canonical_arch(arch).as_str() {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "armv7" => "armhf",
        "i686" => "i386",
        "riscv64" => "riscv64",
        "ppc64le" => "ppc64el",
        "s390x" => "s390x",
        _ => return None,
    })
}

/// Nom de Snap valable : minuscules, chiffres et tirets (2 à 40 caractères, au moins une lettre).
pub fn snap_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        let c = if c.is_ascii_lowercase() || c.is_ascii_digit() { c } else { '-' };
        if !(c == '-' && (out.is_empty() || out.ends_with('-'))) {
            out.push(c);
        }
    }
    let mut out = out.trim_end_matches('-').to_string();
    if !out.chars().any(|c| c.is_ascii_lowercase()) {
        out = format!("app-{out}").trim_end_matches('-').to_string();
    }
    if out.len() < 2 {
        out = format!("{out}-app");
    }
    out.truncate(40);
    out.trim_end_matches('-').to_string()
}

/// Version de Snap valable : lettres, chiffres et « .+~- » (32 caractères au plus), commence et
/// finit par une lettre ou un chiffre.
pub fn snap_version(meta: &Metadata) -> String {
    let v = crate::version::deb_version(meta);
    let v = v.split_once(':').map(|(_, r)| r.to_string()).unwrap_or(v);
    let mut out: String = v.chars().map(|c| if c.is_ascii_alphanumeric() || ".+~-".contains(c) { c } else { '.' }).collect();
    out.truncate(32);
    let out = out.trim_matches(|c: char| !c.is_ascii_alphanumeric()).to_string();
    if out.is_empty() {
        "1.0".into()
    } else {
        out
    }
}

/// Nom de fichier : « nom_version_amd64.snap » (comme snapcraft).
pub fn file_name(meta: &Metadata) -> String {
    let arch = snap_arch(&meta.arch).unwrap_or("all");
    format!("{}_{}_{arch}.snap", snap_name(&meta.name), snap_version(meta))
}

/// Texte YAML entre apostrophes.
fn yq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/* ------------------------------------------------------------------ écriture */

/// Écrit le Snap. Retourne les avertissements.
pub fn write(meta: &Metadata, tree: &Tree, glibc: Option<&str>, out: &Path, sys: &crate::distro::SystemInfo) -> Result<Vec<String>> {
    let arch = crate::version::canonical_arch(&meta.arch);
    let arch = if arch == "noarch" { crate::version::canonical_arch(&sys.arch) } else { arch };
    let Some(sarch) = snap_arch(&arch) else { bail!("err.snap_arch: {arch}") };
    let Some((main, desktop_path)) = main_program(tree, meta) else { bail!("err.snap_no_program") };
    let name = snap_name(&meta.name);
    let mut warnings = vec!["warn.snap_made".to_string()];
    let mut app = tree.clone_shallow();
    let libs = add_host_libs(&mut app, LIBS, &arch, sys)?;
    if libs.windows {
        warnings.push("warn.selfcontained_windows".into());
    }
    if libs.other_arch {
        warnings.push("warn.selfcontained_other_arch".into());
    }
    if libs.added > 0 {
        warnings.push(format!("warn.selfcontained_libs: {}", libs.added));
    }
    if !libs.missing.is_empty() {
        warnings.push(format!("warn.selfcontained_missing: {}", libs.missing.len()));
    }
    if let Some(g) = glibc {
        warnings.push(format!("warn.selfcontained_glibc: {g}"));
    }
    // Lanceur : chemins du Snap, puis le programme principal.
    let multi = multiarch(&arch);
    let launcher = format!(
        "#!/bin/sh\n# Lanceur créé par TAMGA / launcher created by TAMGA\n\
         S=\"${{SNAP:-$(dirname \"$(readlink -f \"$0\")\")}}\"\n\
         export PATH=\"$S/usr/bin:$S/usr/sbin:$S/bin:$PATH\"\n\
         export LD_LIBRARY_PATH=\"$S/{LIBS}:$S/usr/lib:$S/usr/lib/{multi}:$S/usr/lib64:$S/lib/{multi}${{LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}}\"\n\
         export XDG_DATA_DIRS=\"$S/usr/share:${{XDG_DATA_DIRS:-/usr/local/share:/usr/share}}\"\n\
         exec \"$S/{main}\" \"$@\"\n"
    );
    app.add_file_bytes(LAUNCHER, launcher.as_bytes(), 0o755, 0)?;
    // meta/snap.yaml
    let summary: String = {
        let s = if meta.summary.trim().is_empty() { name.clone() } else { meta.summary.trim().to_string() };
        s.chars().take(78).collect()
    };
    let description = if meta.description.trim().is_empty() { summary.clone() } else { meta.description.trim().to_string() };
    let desc_block: String = description.lines().map(|l| format!("  {}\n", l.trim_end())).collect();
    let yaml = format!(
        "name: {name}\nversion: {}\nsummary: {}\ndescription: |\n{desc_block}base: core24\nconfinement: classic\ngrade: stable\narchitectures:\n  - {sarch}\napps:\n  {name}:\n    command: {LAUNCHER}\n",
        yq(&snap_version(meta)),
        yq(&summary)
    );
    app.add_file_bytes("meta/snap.yaml", yaml.as_bytes(), 0o644, 0)?;
    // meta/gui : entrée de menu (pour un programme à fenêtres) et icône.
    let di = desktop_and_icon(tree, meta, &main, desktop_path)?;
    let icon = format!("meta/gui/icon.{}", di.icon_ext);
    app.add_file_bytes(&icon, &di.icon_data, 0o644, 0)?;
    if di.own_desktop {
        let mut d = String::new();
        let mut inside = false;
        for l in di.desktop.lines() {
            let t = l.trim();
            if t.starts_with('[') {
                inside = t == "[Desktop Entry]";
            }
            if t.starts_with("Exec=") {
                // snapd remplace « Exec=<nom> » par la commande du Snap.
                let args: Vec<&str> = t["Exec=".len()..].split_whitespace().skip(1).collect();
                d.push_str(&format!("Exec={name}{}{}\n", if args.is_empty() { "" } else { " " }, args.join(" ")));
            } else if inside && t.starts_with("Icon=") {
                d.push_str(&format!("Icon=${{SNAP}}/{icon}\n"));
            } else if inside && t.starts_with("TryExec=") {
                continue;
            } else {
                d.push_str(l);
                d.push('\n');
            }
        }
        app.add_file_bytes(&format!("meta/gui/{name}.desktop"), d.as_bytes(), 0o644, 0)?;
    }
    write_squashfs(&app, out, backhand::compression::Compressor::Xz)?;
    Ok(warnings)
}

/* ------------------------------------------------------------------ YAML (snap.yaml) */

/// Valeur YAML (ce qu'il faut pour lire un snap.yaml).
#[derive(Clone, Debug, PartialEq)]
pub enum Yaml {
    Str(String),
    List(Vec<Yaml>),
    Map(Vec<(String, Yaml)>),
}

impl Yaml {
    pub fn get(&self, key: &str) -> Option<&Yaml> {
        match self {
            Yaml::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    pub fn str(&self) -> Option<&str> {
        match self {
            Yaml::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn strings(&self) -> Vec<String> {
        match self {
            Yaml::Str(s) => vec![s.clone()],
            Yaml::List(l) => l.iter().filter_map(|v| v.str().map(String::from)).collect(),
            _ => vec![],
        }
    }
}

fn scalar(v: &str) -> String {
    let v = v.trim();
    if let Some(i) = v.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')) {
        return i.replace("''", "'");
    }
    if let Some(i) = v.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
        return i.replace("\\\"", "\"").replace("\\n", "\n");
    }
    // Commentaire en fin de ligne
    match v.find(" #") {
        Some(i) => v[..i].trim_end().to_string(),
        None => v.to_string(),
    }
}

fn inline(v: &str) -> Yaml {
    let v = v.trim();
    if v.starts_with('[') && v.ends_with(']') {
        let inner = &v[1..v.len() - 1];
        return Yaml::List(inner.split(',').map(|x| x.trim()).filter(|x| !x.is_empty()).map(|x| Yaml::Str(scalar(x))).collect());
    }
    Yaml::Str(scalar(v))
}

/// Lit un document YAML simple (clés, listes, textes sur plusieurs lignes).
pub fn parse_yaml(text: &str) -> Yaml {
    let lines: Vec<(usize, &str)> = text
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .map(|l| (l.len() - l.trim_start().len(), l))
        .collect();
    let mut i = 0;
    block(text, &lines, &mut i, 0)
}

fn block(text: &str, lines: &[(usize, &str)], i: &mut usize, indent: usize) -> Yaml {
    let _ = text;
    if *i >= lines.len() {
        return Yaml::Map(vec![]);
    }
    let first = lines[*i].1.trim_start();
    if first.starts_with("- ") || first == "-" {
        let mut list = Vec::new();
        while *i < lines.len() && lines[*i].0 == indent && lines[*i].1.trim_start().starts_with('-') {
            let item = lines[*i].1.trim_start()[1..].trim().to_string();
            *i += 1;
            list.push(Yaml::Str(scalar(&item)));
        }
        return Yaml::List(list);
    }
    let mut map = Vec::new();
    while *i < lines.len() && lines[*i].0 == indent {
        let l = lines[*i].1.trim_start();
        let Some((k, v)) = l.split_once(':') else {
            *i += 1;
            continue;
        };
        let key = scalar(k);
        let v = v.trim();
        *i += 1;
        if v == "|" || v == ">" || v.starts_with("|-") || v.starts_with(">-") || v.starts_with("|+") || v.starts_with(">+") {
            // Texte sur plusieurs lignes, plus indenté que la clé (lignes vides comprises).
            let mut parts = Vec::new();
            while *i < lines.len() && lines[*i].0 > indent {
                parts.push(lines[*i].1.trim().to_string());
                *i += 1;
            }
            let sep = if v.starts_with('>') { " " } else { "\n" };
            map.push((key, Yaml::Str(parts.join(sep))));
        } else if v.is_empty() {
            if *i < lines.len() && lines[*i].0 > indent {
                let child = lines[*i].0;
                map.push((key, block(text, lines, i, child)));
            } else if *i < lines.len() && lines[*i].0 == indent && lines[*i].1.trim_start().starts_with('-') {
                // Liste au même niveau que sa clé (« key:\n- a »).
                map.push((key, block(text, lines, i, indent)));
            } else {
                map.push((key, Yaml::Str(String::new())));
            }
        } else {
            map.push((key, inline(v)));
        }
        // Lignes plus indentées non prévues : ignorées.
        while *i < lines.len() && lines[*i].0 > indent {
            *i += 1;
        }
    }
    Yaml::Map(map)
}

/* ------------------------------------------------------------------ lecture */

/// Lit un Snap sans l'installer et en fait un paquet installable.
pub fn read(path: &Path) -> Result<Package> {
    let file = BufReader::new(std::fs::File::open(path)?);
    let fs = FilesystemReader::from_reader(file).map_err(|e| anyhow::anyhow!("err.snap_bad: {e}"))?;
    let mut files: BTreeMap<String, &backhand::Node<backhand::SquashfsFileReader>> = BTreeMap::new();
    for n in fs.files() {
        files.insert(n.fullpath.to_string_lossy().trim_start_matches('/').to_string(), n);
    }
    let read_file = |rel: &str| -> Option<Vec<u8>> {
        match &files.get(rel)?.inner {
            InnerNode::File(f) => {
                let mut v = Vec::new();
                fs.file(f).reader().read_to_end(&mut v).ok()?;
                Some(v)
            }
            _ => None,
        }
    };
    let Some(yaml) = read_file("meta/snap.yaml") else { bail!("err.snap_bad") };
    let y = parse_yaml(&String::from_utf8_lossy(&yaml));
    let sname = y.get("name").and_then(Yaml::str).map(snap_name).filter(|s| !s.is_empty()).unwrap_or_else(|| "snap".into());
    let version = y.get("version").and_then(Yaml::str).unwrap_or("1.0").to_string();
    let summary = y.get("summary").and_then(Yaml::str).unwrap_or("").to_string();
    let description = y.get("description").and_then(Yaml::str).unwrap_or("").to_string();
    let ours = files.contains_key(LAUNCHER);
    let mut tree = Tree::new()?;
    let dest = format!("opt/{sname}");
    // Un Snap fait par TAMGA retrouve ses chemins d'origine ; un autre va dans /opt/<nom>.
    let place = |rel: &str| -> Option<String> {
        if ours {
            if rel == LAUNCHER || rel == "meta" || rel.starts_with("meta/") || rel == LIBS || rel.starts_with(&format!("{LIBS}/")) {
                return None;
            }
            Some(rel.to_string())
        } else {
            Some(format!("{dest}/{rel}"))
        }
    };
    if !ours {
        tree.insert(&dest, Entry::dir(0o755, 0));
    }
    for node in fs.files() {
        let p = node.fullpath.to_string_lossy().into_owned();
        let rel = p.trim_start_matches('/');
        if rel.is_empty() {
            continue;
        }
        let Some(target) = place(rel) else { continue };
        let mode = (node.header.permissions as u32) & 0o7777;
        let mtime = node.header.mtime as u64;
        match &node.inner {
            InnerNode::Dir(_) => tree.insert(&target, Entry::dir(mode | 0o755, mtime)),
            InnerNode::Symlink(s) => tree.insert(&target, Entry::symlink(&s.link.to_string_lossy(), mtime)),
            InnerNode::File(f) => {
                let mut r = fs.file(f).reader();
                let blob = tree.store.add_reader(&mut r)?;
                tree.insert(&target, Entry::file(blob, mode | 0o444, mtime));
            }
            _ => {}
        }
    }
    let mut warnings = vec![];
    if !ours {
        warnings.push("warn.snap_read".to_string());
        let arch_s = y.get("architectures").map(|a| a.strings()).unwrap_or_default().first().cloned().unwrap_or_default();
        // Une commande par application : /usr/bin/<snap> (ou <snap>.<appli>), comme /snap/bin.
        let mut commands: Vec<(String, String)> = Vec::new();
        if let Some(Yaml::Map(apps)) = y.get("apps") {
            for (app_name, a) in apps {
                let Some(cmd) = a.get("command").and_then(Yaml::str) else { continue };
                let chain = a.get("command-chain").map(|c| c.strings()).unwrap_or_default();
                let full = |c: &str| -> String {
                    let c = c.trim();
                    if c.starts_with('$') || c.starts_with('/') {
                        c.to_string()
                    } else {
                        format!("\"$SNAP/{c}\"")
                    }
                };
                let mut exec: Vec<String> = chain.iter().map(|c| full(c)).collect();
                // « bin/prog --option » : le programme entre guillemets, les options à part.
                let mut parts = cmd.split_whitespace();
                if let Some(prog) = parts.next() {
                    exec.push(full(prog));
                    exec.extend(parts.map(String::from));
                }
                let cname = if *app_name == sname { sname.clone() } else { format!("{sname}.{app_name}") };
                let launcher = format!(
                    "#!/bin/sh\n# Créé par TAMGA à partir d'un Snap / created by TAMGA from a Snap\n\
                     export SNAP=/{dest}\nexport SNAP_NAME={sname}\nexport SNAP_INSTANCE_NAME={sname}\nexport SNAP_VERSION={}\nexport SNAP_REVISION=x1\nexport SNAP_ARCH={arch_s}\n\
                     export SNAP_USER_DATA=\"$HOME/.local/share/{sname}\"\nexport SNAP_USER_COMMON=\"$SNAP_USER_DATA\"\nexport SNAP_DATA=\"$SNAP_USER_DATA\"\nexport SNAP_COMMON=\"$SNAP_USER_DATA\"\n\
                     mkdir -p \"$SNAP_USER_DATA\" 2>/dev/null\nexec {} \"$@\"\n",
                    yq(&version),
                    exec.join(" ")
                );
                tree.add_file_bytes(&format!("usr/bin/{cname}"), launcher.as_bytes(), 0o755, 0)?;
                commands.push((app_name.clone(), cname));
            }
        }
        // Entrées de menu (meta/gui/<appli>.desktop) et icône.
        let mut icon = None;
        for ext in ["svg", "png"] {
            if icon.is_none() {
                icon = read_file(&format!("meta/gui/icon.{ext}")).map(|v| (ext, v));
            }
        }
        let has_icon = icon.is_some();
        if let Some((ext, data)) = icon {
            tree.add_file_bytes(&format!("usr/share/pixmaps/{sname}.{ext}"), &data, 0o644, 0)?;
        }
        let desktops: Vec<String> = files.keys().filter(|k| k.starts_with("meta/gui/") && k.ends_with(".desktop")).cloned().collect();
        for k in desktops {
            let Some(v) = read_file(&k) else { continue };
            let text = String::from_utf8_lossy(&v).into_owned();
            let app_name = k.trim_start_matches("meta/gui/").trim_end_matches(".desktop").to_string();
            let cname = commands.iter().find(|(a, _)| *a == app_name).map(|(_, c)| c.clone()).unwrap_or_else(|| sname.clone());
            let mut out = String::new();
            let mut inside = false;
            for l in text.lines() {
                let t = l.trim();
                if t.starts_with('[') {
                    inside = t == "[Desktop Entry]";
                }
                if t.starts_with("Exec=") {
                    let args: Vec<&str> = t["Exec=".len()..].split_whitespace().skip(1).collect();
                    out.push_str(&format!("Exec=/usr/bin/{cname}{}{}\n", if args.is_empty() { "" } else { " " }, args.join(" ")));
                } else if inside && t.starts_with("Icon=") {
                    let ic = &t["Icon=".len()..];
                    if has_icon && (ic.contains("${SNAP}") || ic.contains("$SNAP")) {
                        out.push_str(&format!("Icon={sname}\n"));
                    } else {
                        out.push_str(&format!("Icon={}\n", ic.replace("${SNAP}", &format!("/{dest}")).replace("$SNAP", &format!("/{dest}"))));
                    }
                } else if inside && t.starts_with("TryExec=") {
                    continue;
                } else {
                    out.push_str(l);
                    out.push('\n');
                }
            }
            let file = if app_name == sname { sname.clone() } else { format!("{sname}-{app_name}") };
            tree.add_file_bytes(&format!("usr/share/applications/{file}.desktop"), out.as_bytes(), 0o644, 0)?;
        }
        let _ = desktop_fields;
    }
    let e = crate::elf::scan(&tree);
    // « 2.10-3build1 » : version 2.10, révision 3build1.
    let v = version.split(|c: char| c == ' ' || c == '/').next().unwrap_or("1.0").to_string();
    let (_, upstream, rev) = crate::version::split_deb_version(&v);
    let meta = Metadata {
        name: sname,
        version: if upstream.is_empty() { v.clone() } else { upstream },
        release: if rev.is_empty() { "1".into() } else { rev },
        arch: e.machine.clone().unwrap_or_else(|| "noarch".into()),
        summary,
        description,
        section: "misc".into(),
        url: y.get("website").and_then(Yaml::str).unwrap_or("").to_string(),
        origin_format: Some(Format::Snap),
        ..Default::default()
    };
    if ours {
        warnings.push("warn.snap_read_ours".into());
    }
    Ok(Package { meta, tree, format: Format::Snap, warnings })
}

/// Le fichier est-il un Snap (SquashFS avec meta/snap.yaml) ?
pub fn is_snap(path: &Path) -> bool {
    let Ok(f) = std::fs::File::open(path) else { return false };
    let mut magic = [0u8; 4];
    if f.take(4).read_exact(&mut magic).is_err() || &magic != b"hsqs" {
        return false;
    }
    let Ok(file) = std::fs::File::open(path) else { return false };
    match FilesystemReader::from_reader(BufReader::new(file)) {
        Ok(fs) => fs.files().any(|n| n.fullpath.to_string_lossy().trim_start_matches('/') == "meta/snap.yaml"),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::Kind;

    #[test]
    fn names() {
        assert_eq!(snap_name("Super_Jeu 2"), "super-jeu-2");
        assert_eq!(snap_name("7z"), "7z");
        assert_eq!(snap_name("42"), "app-42");
        assert_eq!(snap_name("x"), "x-app");
        let m = Metadata { name: "hello".into(), version: "2.10".into(), release: "3build1".into(), arch: "x86_64".into(), epoch: Some(1), ..Default::default() };
        assert_eq!(snap_version(&m), "2.10-3build1");
        assert_eq!(file_name(&m), "hello_2.10-3build1_amd64.snap");
        assert_eq!(snap_arch("aarch64"), Some("arm64"));
        assert_eq!(snap_arch("noarch"), None);
    }

    #[test]
    fn yaml() {
        let y = parse_yaml(
            "name: hello-world\nversion: '6.4'\nsummary: \"The 'hello-world' of snaps\"\ndescription: |\n  First line.\n  Second line.\narchitectures:\n- all\napps:\n  hello-world:\n    command: bin/echo\n  env:\n    command: bin/env --all\n    command-chain: [snap/command-chain/launch]\n    plugs:\n      - home\n",
        );
        assert_eq!(y.get("name").and_then(Yaml::str), Some("hello-world"));
        assert_eq!(y.get("version").and_then(Yaml::str), Some("6.4"));
        assert_eq!(y.get("summary").and_then(Yaml::str), Some("The 'hello-world' of snaps"));
        assert_eq!(y.get("description").and_then(Yaml::str), Some("First line.\nSecond line."));
        assert_eq!(y.get("architectures").unwrap().strings(), vec!["all"]);
        let apps = y.get("apps").unwrap();
        assert_eq!(apps.get("hello-world").unwrap().get("command").and_then(Yaml::str), Some("bin/echo"));
        assert_eq!(apps.get("env").unwrap().get("command-chain").unwrap().strings(), vec!["snap/command-chain/launch"]);
        assert_eq!(apps.get("env").unwrap().get("plugs").unwrap().strings(), vec!["home"]);
    }

    fn sample() -> Package {
        let meta = Metadata { name: "bonjour".into(), version: "1.0".into(), release: "1".into(), arch: "x86_64".into(), summary: "Bonjour".into(), ..Default::default() };
        crate::convert::package_from_parts(
            meta,
            &[
                ("usr/bin/bonjour", b"#!/bin/sh\necho bonjour\n", 0o755),
                ("usr/share/applications/bonjour.desktop", b"[Desktop Entry]\nType=Application\nName=Bonjour\nExec=bonjour %U\nIcon=bonjour\nCategories=Utility;\n", 0o644),
                ("usr/share/bonjour/data.txt", b"x", 0o644),
            ],
            Format::Deb,
        )
        .unwrap()
    }

    /// Paquet → Snap → paquet : on retrouve les mêmes fichiers.
    #[test]
    fn round_trip() {
        let d = tempfile::tempdir().unwrap();
        let pkg = sample();
        let out = d.path().join(file_name(&pkg.meta));
        let sys = crate::distro::SystemInfo { arch: "x86_64".into(), ..Default::default() };
        write(&pkg.meta, &pkg.tree, None, &out, &sys).unwrap();
        assert!(is_snap(&out));
        assert_eq!(crate::detect::detect(&out), crate::detect::Detected::Package(Format::Snap));
        // Contenu du Snap lui-même
        let fs = FilesystemReader::from_reader(BufReader::new(std::fs::File::open(&out).unwrap())).unwrap();
        let names: Vec<String> = fs.files().map(|n| n.fullpath.to_string_lossy().into_owned()).collect();
        for want in ["/meta/snap.yaml", "/meta/gui/bonjour.desktop", "/meta/gui/icon.png", "/tamga-launch", "/usr/bin/bonjour"] {
            assert!(names.iter().any(|n| n == want), "{want} absent : {names:?}");
        }
        let back = read(&out).unwrap();
        assert_eq!(back.meta.name, "bonjour");
        assert_eq!((back.meta.version.as_str(), back.meta.release.as_str()), ("1.0", "1"));
        assert!(back.tree.get("usr/bin/bonjour").map(|e| e.mode & 0o111 != 0).unwrap_or(false));
        assert!(back.tree.get("usr/share/bonjour/data.txt").is_some());
        assert!(back.tree.get("tamga-launch").is_none() && back.tree.get("meta/snap.yaml").is_none());
    }

    /// Un Snap d'ailleurs : contenu dans /opt/<nom>, une commande par application, le menu.
    #[test]
    fn foreign_snap() {
        let d = tempfile::tempdir().unwrap();
        let mut t = Tree::new().unwrap();
        t.add_file_bytes("meta/snap.yaml", b"name: hello-world\nversion: 6.4\nsummary: The hello-world of snaps\narchitectures: [all]\napps:\n  hello-world:\n    command: bin/echo\n  env:\n    command: bin/env\n", 0o644, 0).unwrap();
        t.add_file_bytes("meta/gui/hello-world.desktop", b"[Desktop Entry]\nName=Hello\nExec=hello-world\nIcon=${SNAP}/meta/gui/icon.png\n", 0o644, 0).unwrap();
        t.add_file_bytes("meta/gui/icon.png", b"\x89PNG....", 0o644, 0).unwrap();
        t.add_file_bytes("bin/echo", b"#!/bin/sh\necho Hello World!\n", 0o755, 0).unwrap();
        t.add_file_bytes("bin/env", b"#!/bin/sh\nenv\n", 0o755, 0).unwrap();
        let out = d.path().join("hello-world_29.snap");
        write_squashfs(&t, &out, backhand::compression::Compressor::Xz).unwrap();
        let back = read(&out).unwrap();
        assert_eq!(back.meta.name, "hello-world");
        assert_eq!(back.meta.version, "6.4");
        assert!(back.tree.get("opt/hello-world/bin/echo").is_some());
        let launcher = |p: &str| match &back.tree.get(p).unwrap().kind {
            Kind::File(b) => String::from_utf8(back.tree.store.read_all(b).unwrap()).unwrap(),
            _ => panic!(),
        };
        assert!(launcher("usr/bin/hello-world").contains("exec \"$SNAP/bin/echo\" \"$@\""));
        assert!(launcher("usr/bin/hello-world.env").contains("$SNAP/bin/env"));
        let desk = launcher("usr/share/applications/hello-world.desktop");
        assert!(desk.contains("Exec=/usr/bin/hello-world") && desk.contains("Icon=hello-world"));
        assert!(back.tree.get("usr/share/pixmaps/hello-world.png").is_some());
    }
}
