//! Programmes Java (.jar) : transformés en paquet Linux (dossier /opt, commande, menu, icône),
//! avec Java en dépendance ou inclus dans le paquet (Eclipse Temurin, comme install4j).
//! Java applications (.jar) packaged for Linux, optionally with a bundled Java runtime.

use crate::model::{Format, Metadata, Package};
use crate::repos::{Fetcher, Progress, RepoPackage};
use crate::tree::{Entry, Tree};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Ce que TAMGA sait d'un programme Java.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct JavaInfo {
    /// Version minimale de Java (8, 11, 17, 21…), lue dans les fichiers .class.
    pub min_version: u32,
    /// Programme à fenêtres (Swing, AWT, JavaFX, SWT…) ?
    pub gui: bool,
    /// Le .jar dans le paquet (« opt/nom/nom.jar »).
    pub jar: String,
    /// Nom affiché (« Mon Programme »).
    #[serde(default)]
    pub title: String,
    /// Java est inclus dans le paquet (pas de dépendance).
    #[serde(default)]
    pub bundled: bool,
    /// Programme installé par son propre installateur (install4j, IzPack) : ses lanceurs sont
    /// gardés, et `jar` désigne alors le dossier du programme (« opt/nom »).
    #[serde(default)]
    pub external: bool,
}

/// Informations lues dans le .jar (pour l'assistant).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct JarDetails {
    pub id: String,
    pub title: String,
    pub version: String,
    pub vendor: String,
    pub main_class: String,
    pub min_version: u32,
    pub gui: bool,
    /// Icône (trouvée dans le .jar, ou créée par TAMGA), en « data:image/png;base64,… ».
    pub icon: Option<String>,
    /// L'icône a été créée par TAMGA (le .jar n'en contient pas).
    #[serde(default)]
    pub icon_generated: bool,
    /// Le manifeste cite d'autres .jar (Class-Path) qui ne sont pas fournis.
    pub class_path: Vec<String>,
}

/// Ce que l'utilisateur a choisi dans l'assistant (tout est facultatif).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct JarChoices {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    /// Catégorie du menu (« Office », « Game », « Development »…).
    #[serde(default)]
    pub category: Option<String>,
    /// Image choisie pour l'icône (.png, .jpg, .ico…).
    #[serde(default)]
    pub icon_path: Option<String>,
    /// Utiliser l'icône créée par TAMGA, même si le .jar en contient une.
    #[serde(default)]
    pub icon_auto: bool,
    /// Éditeur (auteur, entreprise) : remplace le « vendor » du manifeste.
    #[serde(default)]
    pub publisher: Option<String>,
    /// Windows : langues proposées par l'installateur (vide = les 7 langues de TAMGA).
    #[serde(default)]
    pub win_languages: Vec<String>,
    /// Windows : fichier texte de la licence à accepter pendant l'installation.
    #[serde(default)]
    pub license_path: Option<String>,
    /// Linux, Java inclus : processeur de la machine visée (« aarch64 » pour un Raspberry Pi
    /// en 64 bits…). Vide : celui de cet ordinateur.
    #[serde(default)]
    pub machine: Option<String>,
}

/// Version de Java d'un fichier .class (octets 6-7 : 52 → Java 8, 65 → Java 21).
pub fn class_java_version(head: &[u8]) -> Option<u32> {
    if head.len() < 8 || head[..4] != [0xCA, 0xFE, 0xBA, 0xBE] {
        return None;
    }
    let major = u16::from_be_bytes([head[6], head[7]]) as u32;
    (major >= 45).then(|| (major.saturating_sub(44)).max(1))
}

/// Champs du manifeste (lignes de suite commençant par une espace).
pub fn parse_manifest(text: &str) -> HashMap<String, String> {
    let mut out: HashMap<String, String> = HashMap::new();
    let mut last: Option<String> = None;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if let Some(cont) = line.strip_prefix(' ') {
            if let Some(k) = &last {
                if let Some(v) = out.get_mut(k) {
                    v.push_str(cont);
                }
            }
            continue;
        }
        if line.is_empty() {
            // Les sections suivantes concernent des fichiers précis : seule la première compte.
            if !out.is_empty() {
                break;
            }
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            out.insert(k.trim().to_string(), v.trim().to_string());
            last = Some(k.trim().to_string());
        }
    }
    out
}

/// Largeur et hauteur d'une image PNG.
fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 24 || &b[..8] != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    Some((u32::from_be_bytes(b[16..20].try_into().ok()?), u32::from_be_bytes(b[20..24].try_into().ok()?)))
}

/// Nom technique : minuscules, chiffres, tirets (« Mon Programme » → « mon-programme »).
pub fn tech_name(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let c = c.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() || c == '.' || c == '+' {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let t = out.trim_matches(|c| c == '-' || c == '.').to_string();
    if t.is_empty() {
        "java-app".into()
    } else {
        t
    }
}

/// « MonProgramme-2.4.1.jar » → (« MonProgramme », « 2.4.1 »).
fn split_file_name(stem: &str) -> (String, Option<String>) {
    let bytes: Vec<char> = stem.chars().collect();
    for i in (1..bytes.len()).rev() {
        if (bytes[i - 1] == '-' || bytes[i - 1] == '_') && bytes[i].is_ascii_digit() {
            let v: String = bytes[i..].iter().collect();
            if v.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_') {
                return (bytes[..i - 1].iter().collect(), Some(v.replace('_', ".")));
            }
        }
    }
    (stem.to_string(), None)
}

pub(crate) struct Scan {
    pub(crate) manifest: HashMap<String, String>,
    pub(crate) min_version: u32,
    pub(crate) gui: bool,
    pub(crate) icon: Option<Vec<u8>>,
}

/// Lit le .jar : manifeste, version de Java, programme à fenêtres, icône.
fn scan(path: &Path) -> Result<Scan> {
    let f = std::fs::File::open(path).with_context(|| format!("ouverture de {}", path.display()))?;
    scan_reader(f)
}

/// Comme `scan`, depuis un fichier déjà ouvert (un .jar rangé dans un paquet).
pub(crate) fn scan_reader<R: std::io::Read + std::io::Seek>(f: R) -> Result<Scan> {
    let mut za = zip::ZipArchive::new(f).map_err(|_| anyhow::anyhow!("err.jar_invalid"))?;
    let manifest = match za.by_name("META-INF/MANIFEST.MF") {
        Ok(mut m) => {
            let mut s = String::new();
            m.read_to_string(&mut s)?;
            parse_manifest(&s)
        }
        Err(_) => HashMap::new(),
    };
    let main = manifest.get("Main-Class").cloned().unwrap_or_default();
    let main_path = format!("{}.class", main.replace('.', "/"));
    let mut min_version = 0;
    let mut gui = false;
    let mut best_icon: Option<(u32, Vec<u8>)> = None;
    let gui_marks: [&[u8]; 7] = [b"javax/swing/", b"java/awt/", b"javafx/", b"org/eclipse/swt/", b"com/badlogic/gdx/", b"org/lwjgl/", b"com/jme3/"];
    let mut classes_seen = 0;
    for i in 0..za.len() {
        let mut e = za.by_index(i)?;
        if e.is_dir() {
            continue;
        }
        let name = e.name().to_string();
        let lower = name.to_ascii_lowercase();
        // Les classes « META-INF/versions/N/ » (jar multi-version) et module-info.class ne
        // servent qu'aux versions récentes de Java : elles ne fixent pas la version minimale.
        let optional = name.starts_with("META-INF/versions/") || name.ends_with("module-info.class");
        if name.ends_with(".class") && !optional && (name == main_path || classes_seen < 3000) {
            classes_seen += 1;
            let mut data = Vec::new();
            e.by_ref().take(4 * 1024 * 1024).read_to_end(&mut data)?;
            if let Some(v) = class_java_version(&data) {
                if name == main_path || v > min_version {
                    min_version = min_version.max(v);
                }
            }
            if !gui && gui_marks.iter().any(|m| data.windows(m.len()).any(|w| w == *m)) {
                gui = true;
            }
        } else if lower.ends_with(".png") && (lower.contains("icon") || lower.contains("logo") || !name.contains('/')) && e.size() < 2 * 1024 * 1024 {
            let mut data = Vec::new();
            e.read_to_end(&mut data)?;
            if let Some((w, h)) = png_size(&data) {
                // Une icône est carrée ; on préfère la plus grande jusqu'à 512 px.
                let square = w == h && (16..=1024).contains(&w);
                let score = if square { w.min(512) + if lower.contains("icon") { 1000 } else { 0 } } else { 0 };
                if score > 0 && best_icon.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                    best_icon = Some((score, data));
                }
            }
        }
    }
    if min_version == 0 {
        min_version = 8;
    }
    Ok(Scan { manifest, min_version: min_version.max(8), gui, icon: best_icon.map(|(_, d)| d) })
}

/// Informations d'un .jar, pour l'assistant.
pub fn details(path: &Path) -> Result<JarDetails> {
    let s = scan(path)?;
    let m = &s.manifest;
    let main_class = m.get("Main-Class").cloned().unwrap_or_default();
    if main_class.is_empty() {
        bail!("err.jar_no_main");
    }
    let stem = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "app".into());
    let (base, file_ver) = split_file_name(&stem);
    let pick = |keys: &[&str]| keys.iter().find_map(|k| m.get(*k).filter(|v| !v.trim().is_empty()).cloned());
    let title = pick(&["Implementation-Title", "Bundle-Name", "Specification-Title", "Application-Name"]).unwrap_or(base);
    let version = pick(&["Implementation-Version", "Bundle-Version", "Specification-Version"]).or(file_ver).unwrap_or_else(|| "1.0".into());
    // « Created-By » désigne l'outil de fabrication (version de Java, Maven…), pas l'éditeur.
    let vendor = pick(&["Implementation-Vendor", "Bundle-Vendor", "Specification-Vendor"]).unwrap_or_default();
    let class_path: Vec<String> = m.get("Class-Path").map(|c| c.split_whitespace().map(String::from).filter(|x| x.ends_with(".jar")).collect()).unwrap_or_default();
    let found = s.icon.as_ref().and_then(|d| crate::icons::load(d).ok());
    let icon_generated = found.is_none();
    let icon_img = found.unwrap_or_else(|| crate::icons::generated(&title));
    let icon = Some(crate::icons::data_url(&icon_img));
    Ok(JarDetails {
        id: tech_name(&title),
        title,
        version: version.split_whitespace().next().unwrap_or("1.0").to_string(),
        vendor,
        main_class,
        min_version: s.min_version,
        gui: s.gui,
        icon,
        icon_generated,
        class_path,
    })
}

fn clean_text(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() && !"\"'`$\\".contains(*c)).collect::<String>().trim().to_string()
}

/// Script /usr/bin/<nom> : le Java inclus s'il existe, sinon celui de l'ordinateur.
/// `app_dir` : dossier du programme (« usr/share/nom », ou « usr/lib/nom » avec Java inclus).
pub fn launcher_in(app_dir: &str, id: &str, title: &str, min: u32) -> String {
    launcher(id, title, min).replace(&format!("APP_DIR=\"/usr/share/{id}\""), &format!("APP_DIR=\"/{app_dir}\""))
}

/// Commande /usr/bin d'un programme installé par son propre installateur, avec le Java inclus
/// dans /<app_dir>/jre (install4j lit INSTALL4J_JAVA_HOME_OVERRIDE, les autres JAVA_HOME).
pub fn external_wrapper(app_dir: &str, target: &str, title: &str) -> String {
    let t = clean_text(title);
    format!(
        "#!/bin/sh\n\
         # Créé par TAMGA : lance « {t} » avec le Java inclus dans le paquet.\n\
         JAVA_HOME=\"/{app_dir}/jre\"\n\
         INSTALL4J_JAVA_HOME_OVERRIDE=\"$JAVA_HOME\"\n\
         PATH=\"$JAVA_HOME/bin:$PATH\"\n\
         export JAVA_HOME INSTALL4J_JAVA_HOME_OVERRIDE PATH\n\
         exec \"{target}\" \"$@\"\n"
    )
}

pub fn launcher(id: &str, title: &str, min: u32) -> String {
    let t = clean_text(title);
    format!(
        "#!/bin/sh\n\
         # Créé par TAMGA : lance le programme Java « {t} ».\n\
         APP_DIR=\"/usr/share/{id}\"\n\
         if [ -x \"$APP_DIR/jre/bin/java\" ]; then\n\
         \tJAVA=\"$APP_DIR/jre/bin/java\"\n\
         elif [ -n \"$JAVA_HOME\" ] && [ -x \"$JAVA_HOME/bin/java\" ]; then\n\
         \tJAVA=\"$JAVA_HOME/bin/java\"\n\
         elif command -v java >/dev/null 2>&1; then\n\
         \tJAVA=java\n\
         else\n\
         \tMSG=\"{t} : Java {min} (ou plus récent) est nécessaire. / {t} needs Java {min} or newer.\"\n\
         \techo \"$MSG\" >&2\n\
         \tcommand -v notify-send >/dev/null 2>&1 && notify-send \"{t}\" \"$MSG\"\n\
         \texit 1\n\
         fi\n\
         exec \"$JAVA\" $JAVA_OPTS -jar \"$APP_DIR/{id}.jar\" \"$@\"\n"
    )
}

fn desktop_entry(id: &str, title: &str, comment: &str, category: &str) -> String {
    let cat = if category.trim().is_empty() { "Utility" } else { category.trim() };
    format!(
        "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec={id} %F\nIcon={id}\nTerminal=false\nCategories={};\nStartupWMClass={}\n",
        clean_text(title),
        clean_text(comment),
        clean_text(cat).trim_end_matches(';'),
        clean_text(title)
    )
}

/// Transforme le .jar en paquet : /usr/share/<nom>/<nom>.jar, /usr/bin/<nom>, menu et icône.
pub fn read(path: &Path, choices: &JarChoices) -> Result<Package> {
    let d = details(path)?;
    let s = scan(path)?;
    let title = choices.title.clone().filter(|t| !t.trim().is_empty()).unwrap_or(d.title.clone());
    let id = choices.id.clone().map(|i| tech_name(&i)).filter(|i| !i.is_empty()).unwrap_or_else(|| tech_name(&title));
    let version = choices.version.clone().filter(|v| !v.trim().is_empty()).unwrap_or(d.version.clone());
    let summary = choices
        .summary
        .clone()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| format!("{title} (Java application)"));
    let mut description = choices.description.clone().filter(|v| !v.trim().is_empty()).unwrap_or_else(|| {
        format!("{title} is a Java application (needs Java {} or newer).\nPackaged by TAMGA from {}.", d.min_version, path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())
    });
    let vendor = choices.publisher.clone().map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).unwrap_or(d.vendor.clone());
    if !vendor.is_empty() && !description.contains(&vendor) {
        description.push_str(&format!("\nPublisher: {vendor}"));
    }
    let now = crate::tarutil::now();
    let mut tree = Tree::new()?;
    let jar_rel = format!("usr/share/{id}/{id}.jar");
    {
        let mut f = std::fs::File::open(path)?;
        let blob = tree.store.add_reader(&mut f)?;
        tree.insert(&jar_rel, Entry::file(blob, 0o644, now));
    }
    tree.add_file_bytes(&format!("usr/bin/{id}"), launcher(&id, &title, d.min_version).as_bytes(), 0o755, now)?;
    let mut warnings: Vec<String> = Vec::new();
    // Icône : l'image choisie, sinon celle du .jar, sinon une icône créée par TAMGA
    // (programme à fenêtres). Toutes les tailles des menus Linux sont fabriquées.
    let icon = match &choices.icon_path {
        Some(p) if !p.trim().is_empty() => {
            let data = std::fs::read(p).with_context(|| format!("lecture de l'icône {p}"))?;
            Some(crate::icons::load(&data)?)
        }
        _ if choices.icon_auto => None,
        _ => s.icon.as_ref().and_then(|d| crate::icons::load(d).ok()),
    };
    let icon = match icon {
        Some(i) => Some(i),
        None if d.gui || choices.icon_auto => {
            warnings.push("warn.icon_generated".into());
            Some(crate::icons::generated(&title))
        }
        None => None,
    };
    if let Some(img) = &icon {
        let src = img.width();
        for size in crate::icons::LINUX_SIZES {
            // On n'agrandit pas une petite image au-delà du double (elle deviendrait floue).
            if size > src * 2 && size > 48 {
                continue;
            }
            let png = crate::icons::png(img, size)?;
            tree.add_file_bytes(&format!("usr/share/icons/hicolor/{size}x{size}/apps/{id}.png"), &png, 0o644, now)?;
        }
    }
    if d.gui {
        tree.add_file_bytes(
            &format!("usr/share/applications/{id}.desktop"),
            desktop_entry(&id, &title, &summary, choices.category.as_deref().unwrap_or("")).as_bytes(),
            0o644,
            now,
        )?;
    }
    if !d.class_path.is_empty() {
        warnings.push("warn.jar_classpath".into());
    }
    let meta = Metadata {
        name: id.clone(),
        version,
        release: "1".into(),
        arch: "noarch".into(),
        summary,
        description,
        license: String::new(),
        url: choices.url.clone().unwrap_or_default(),
        section: "java".into(),
        java: Some(JavaInfo { min_version: d.min_version, gui: d.gui, jar: jar_rel, title: title.clone(), bundled: false, external: false }),
        ..Default::default()
    };
    crate::vlog!("java", "{} → paquet {} {} : Java ≥ {}, {}", path.display(), meta.name, meta.version, d.min_version, if d.gui { "programme à fenêtres" } else { "programme en ligne de commande" });
    Ok(Package { meta, tree, format: Format::Tar, warnings })
}

// ---------------------------------------------------------------------------
// Java inclus : Eclipse Temurin (adoptium.net)
// ---------------------------------------------------------------------------

/// Version de Java à inclure : la plus petite version « LTS » suffisante.
pub fn lts_for(min: u32) -> u32 {
    [8, 11, 17, 21, 25].into_iter().find(|v| *v >= min).unwrap_or(min)
}

fn adoptium_arch(machine: &str) -> Option<&'static str> {
    Some(match machine {
        "x86_64" => "x64",
        "aarch64" => "aarch64",
        "armv7" => "arm",
        "ppc64le" => "ppc64le",
        "s390x" => "s390x",
        "riscv64" => "riscv64",
        _ => return None,
    })
}

/// Un Java téléchargé (archive .tar.gz vérifiée, en cache).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Runtime {
    pub archive: PathBuf,
    pub version: String,
    pub feature: u32,
    pub machine: String,
}

/// Télécharge (ou reprend du cache) le Java Temurin pour `machine`, os = « linux » ou « windows ».
pub fn fetch_runtime(min: u32, machine: &str, os: &str, progress: Progress) -> Result<Runtime> {
    let feature = lts_for(min);
    let Some(arch) = adoptium_arch(machine) else { bail!("err.jre_unavailable") };
    let mut f = Fetcher::new(progress.clone());
    let api = format!("https://api.adoptium.net/v3/assets/latest/{feature}/hotspot?architecture={arch}&image_type=jre&os={os}&vendor=eclipse");
    progress("bundle.java", &format!("Eclipse Temurin {feature} ({arch})"));
    let text = f.text(&api, 24 * 3600).map_err(|e| anyhow::anyhow!("err.jre_unavailable: {e:#}"))?;
    let v: serde_json::Value = serde_json::from_str(&text).context("réponse d'adoptium.net illisible")?;
    let first = v.as_array().and_then(|a| a.first()).ok_or_else(|| anyhow::anyhow!("err.jre_unavailable"))?;
    let pkg = &first["binary"]["package"];
    let link = pkg["link"].as_str().ok_or_else(|| anyhow::anyhow!("err.jre_unavailable"))?;
    let version = first["version"]["semver"].as_str().or_else(|| first["release_name"].as_str()).unwrap_or("").to_string();
    let rp = RepoPackage {
        name: format!("temurin-{feature}-jre"),
        version: version.clone(),
        url: link.to_string(),
        sha256: pkg["checksum"].as_str().map(String::from),
        size: pkg["size"].as_u64().unwrap_or(0),
    };
    let archive = f.package(&rp, "adoptium.net")?;
    crate::vlog!("java", "Java inclus : Eclipse Temurin {version} ({arch}, {os}) — {}", archive.display());
    Ok(Runtime { archive, version, feature, machine: machine.to_string() })
}

/// Ajoute le Java (archive .tar.gz) dans l'arbre sous `<app_dir>/jre`.
pub fn add_runtime(tree: &mut Tree, rt: &Runtime, app_dir: &str) -> Result<()> {
    let file = std::fs::File::open(&rt.archive)?;
    let mut dec = crate::compress::auto_decoder(file)?;
    let before: std::collections::BTreeSet<String> = tree.entries.keys().cloned().collect();
    crate::tarutil::read_tar_into(&mut dec, tree, |_| crate::tarutil::Sink::Tree)?;
    // Le dossier de premier niveau de l'archive (« jdk-21.0.5+11-jre ») devient opt/<nom>/jre.
    let tops: std::collections::BTreeSet<String> = tree
        .entries
        .keys()
        .filter(|k| !before.contains(*k))
        .filter_map(|k| k.split('/').next().map(String::from))
        .collect();
    let dest = format!("{app_dir}/jre");
    for top in tops {
        if before.contains(&top) {
            continue;
        }
        tree.move_prefix(&top, &dest);
    }
    Ok(())
}

/// Lit l'archive du Java dans un arbre à part (pour connaître les bibliothèques qu'il utilise).
pub fn runtime_elf(rt: &Runtime) -> Result<crate::elf::ElfInfo> {
    let mut t = Tree::new()?;
    add_runtime(&mut t, rt, "usr/lib/x")?;
    Ok(crate::elf::scan(&t))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn helpers() {
        let mut c = vec![0xCA, 0xFE, 0xBA, 0xBE, 0, 0, 0, 65];
        assert_eq!(class_java_version(&c), Some(21));
        c[7] = 52;
        assert_eq!(class_java_version(&c), Some(8));
        let m = parse_manifest("Manifest-Version: 1.0\r\nMain-Class: org.example.\r\n VeryLongMain\r\nImplementation-Title: Mon Programme\r\n\r\nName: x\r\nFoo: bar\r\n");
        assert_eq!(m.get("Main-Class").unwrap(), "org.example.VeryLongMain");
        assert!(m.get("Foo").is_none());
        assert_eq!(tech_name("Mon Programme 2"), "mon-programme-2");
        assert_eq!(split_file_name("MyApp-2.4.1"), ("MyApp".to_string(), Some("2.4.1".to_string())));
        assert_eq!(split_file_name("tool"), ("tool".to_string(), None));
        assert_eq!(lts_for(9), 11);
        assert_eq!(lts_for(21), 21);
        assert_eq!(lts_for(8), 8);
        assert!(launcher("app", "App \"x\"", 17).contains("Java 17"));
        assert!(launcher_in("usr/lib/app", "app", "App", 17).contains("APP_DIR=\"/usr/lib/app\""));
    }
}

/// Un format de l'assistant : (identifiant, format, distribution, sous-dossier).
/// Installateurs Windows de l'assistant.
pub fn wizard_windows(id: &str) -> Option<crate::winpack::Kind> {
    match id {
        "win-setup" => Some(crate::winpack::Kind::Setup),
        "win-portable" => Some(crate::winpack::Kind::Portable),
        _ => None,
    }
}

/// Installateur Windows (setup.exe) ou version portable (.exe) du programme Java, avec le Java
/// pour Windows inclus (Eclipse Temurin) : il marche sur tout ordinateur Windows 64 bits.
pub fn build_windows(pkg: &Package, jar: &Path, choices: &JarChoices, kind: crate::winpack::Kind, out: &Path, progress: Progress) -> Result<crate::convert::ConvertResult> {
    use crate::winpack::{Launch, Manifest, Source};
    let j = pkg.meta.java.as_ref().context("err.jar_invalid")?;
    let id = pkg.meta.name.clone();
    let title = j.title.clone();
    let version = pkg.meta.version.clone();
    let publisher = choices
        .publisher
        .clone()
        .filter(|p| !p.trim().is_empty())
        .or_else(|| pkg.meta.description.lines().find_map(|l| l.strip_prefix("Publisher: ").map(|p| p.trim().to_string())))
        .unwrap_or_default();
    // Icône : la plus grande fabriquée pour Linux, sinon une icône créée (toujours une icône sous Windows).
    let png = [512u32, 256, 128, 64, 48, 32]
        .iter()
        .find_map(|s| pkg.tree.read(&format!("usr/share/icons/hicolor/{s}x{s}/apps/{id}.png")).ok());
    let img = match png {
        Some(p) => crate::icons::load(&p)?,
        None => crate::icons::generated(&title),
    };
    let ico = crate::icons::ico(&img)?;
    // Java pour Windows : archive .zip ; son dossier principal devient « jre ».
    let rt = fetch_runtime(j.min_version, "x86_64", "windows", progress.clone())?;
    let mut files: Vec<(String, Source)> = vec![(format!("{id}.jar"), Source::File(jar.to_path_buf())), (format!("{id}.ico"), Source::Bytes(ico.clone()))];
    let mut za = zip::ZipArchive::new(std::fs::File::open(&rt.archive)?).context("archive de Java pour Windows illisible")?;
    for i in 0..za.len() {
        let mut e = za.by_index(i)?;
        if e.is_dir() {
            continue;
        }
        let name = e.name().to_string();
        let Some((_, rest)) = name.split_once('/') else { continue };
        let mut data = Vec::with_capacity(e.size() as usize);
        e.read_to_end(&mut data)?;
        files.push((format!("jre/{rest}"), Source::Bytes(data)));
    }
    let license = match &choices.license_path {
        Some(p) if !p.trim().is_empty() => {
            let raw = std::fs::read(p).with_context(|| format!("lecture de la licence {p}"))?;
            let text = String::from_utf8(raw.clone()).unwrap_or_else(|_| raw.iter().map(|&b| b as char).collect());
            std::collections::BTreeMap::from([(String::new(), text)])
        }
        _ => Default::default(),
    };
    let gui = j.gui;
    let man = Manifest {
        format: tamga_sfx::FORMAT,
        kind: Some(kind),
        id: id.clone(),
        name: title.clone(),
        version: version.clone(),
        publisher,
        url: pkg.meta.url.clone(),
        languages: choices.win_languages.clone(),
        license,
        launch: Launch {
            exe: if gui { "jre\\bin\\javaw.exe".into() } else { "jre\\bin\\java.exe".into() },
            args: vec!["-jar".into(), format!("{{app}}\\{id}.jar")],
            console_exe: Some("jre\\bin\\java.exe".into()),
            console: !gui,
        },
        icon: Some(format!("{id}.ico")),
        // Programme en ligne de commande : pas de raccourcis par défaut (ils ouvriraient une
        // fenêtre noire qui se referme aussitôt).
        desktop_shortcut: gui,
        start_menu: gui,
        ..Default::default()
    };
    std::fs::create_dir_all(out)?;
    let file = out.join(match kind {
        crate::winpack::Kind::Portable => format!("{id}-{version}-portable.exe"),
        _ => format!("{id}-{version}-setup.exe"),
    });
    let p = progress.clone();
    let size = crate::winpack::build(&man, files, Some(&ico), &file, &|f| {
        if f.ends_with(".jar") || f.ends_with(".ico") {
            p("wizard.building", f);
        }
    })?;
    let mut warnings = vec!["warn.java_bundled".to_string()];
    if !gui {
        warnings.push("warn.win_console".into());
    }
    Ok(crate::convert::ConvertResult {
        path: file.to_string_lossy().to_string(),
        size,
        format: Format::Tar,
        install_command: String::new(),
        depends: vec![],
        warnings,
        bundled: vec![format!("Eclipse Temurin {} (Windows x64)", rt.version)],
        added: vec![],
    })
}

pub fn wizard_target(id: &str) -> Option<(Format, crate::deps::TargetDistro, &'static str)> {
    use crate::deps::TargetDistro as D;
    Some(match id {
        "deb" => (Format::Deb, D::Debian, ""),
        "rpm" => (Format::Rpm, D::Fedora, ""),
        "rpm-suse" => (Format::Rpm, D::Suse, "opensuse"),
        "arch" => (Format::Arch, D::Arch, ""),
        "sh" => (Format::Sh, D::Any, ""),
        "tar" => (Format::Tar, D::Any, ""),
        _ => return None,
    })
}

/// Résultat de l'assistant pour un format.
#[derive(Clone, Debug, Serialize)]
pub struct WizardItem {
    pub target: String,
    pub result: Option<crate::convert::ConvertResult>,
    pub error: Option<String>,
}

/// Assistant « Créer un installateur » : le .jar devient plusieurs installateurs d'un coup.
pub fn build_installers(
    jar: &Path,
    choices: &JarChoices,
    java_bundle: bool,
    targets: &[String],
    out: &Path,
    sys: &crate::distro::SystemInfo,
    progress: Progress,
    mut on_item: impl FnMut(&WizardItem),
) -> Result<Vec<WizardItem>> {
    let pkg = read(jar, choices)?;
    let (_, elf) = crate::convert::analyze(&pkg, jar);
    let mut items = Vec::new();
    for t in targets {
        if let Some(kind) = wizard_windows(t) {
            progress("wizard.building", t);
            let r = if crate::winpack::available() { build_windows(&pkg, jar, choices, kind, &out.join("windows"), progress.clone()) } else { Err(anyhow::anyhow!("err.win_unavailable")) };
            let item = match r {
                Ok(r) => WizardItem { target: t.clone(), result: Some(r), error: None },
                Err(e) => WizardItem { target: t.clone(), result: None, error: Some(format!("{e:#}")) },
            };
            on_item(&item);
            items.push(item);
            continue;
        }
        let Some((format, distro, sub)) = wizard_target(t) else { continue };
        progress("wizard.building", t);
        let output = if sub.is_empty() { out.to_path_buf() } else { out.join(sub) };
        std::fs::create_dir_all(&output)?;
        // Java inclus : le paquet est fait pour la machine choisie (son Java avec lui).
        let meta = crate::convert::MetaOverride {
            arch: choices.machine.clone().filter(|m| java_bundle && !m.trim().is_empty() && m != "auto"),
            ..Default::default()
        };
        let opts = crate::convert::ConvertOptions {
            format,
            distro,
            meta,
            deps: None,
            include_scripts: false,
            usrmerge: true,
            online: java_bundle,
            output,
            compression: None,
            bundle: false,
            bundled: None,
            fixperms: true,
            as_folder: false,
            java_bundle,
            snap_strict: false,
            repair: false,
        };
        let r = crate::convert::convert_with_progress(&pkg, &elf, &opts, sys, Some(progress.clone()));
        let item = match r {
            Ok(r) => WizardItem { target: t.clone(), result: Some(r), error: None },
            Err(e) => WizardItem { target: t.clone(), result: None, error: Some(format!("{e:#}")) },
        };
        on_item(&item);
        items.push(item);
    }
    Ok(items)
}
