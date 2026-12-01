//! Récupérer le programme Java d'un paquet ou d'un installateur : un seul fichier .jar qui se
//! lance avec « java -jar ». Ce n'est possible que pour un programme écrit en Java : TAMGA
//! retrouve son .jar principal, la classe de démarrage et les autres .jar dont il a besoin
//! (dans les lanceurs, la configuration jpackage ou le manifeste), puis les réunit.
//! Extract the Java program of a package or installer as one runnable .jar.

use crate::model::Package;
use crate::tree::{basename, parent, Kind, Tree};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Read, Write};
use std::path::Path;

/// Programme Java trouvé dans un paquet.
#[derive(Clone, Debug, Default, Serialize)]
pub struct JavaApp {
    /// Classe de démarrage (« com.exemple.Main »).
    pub main_class: String,
    /// .jar principal dans le paquet (vide s'il n'est pas connu).
    pub main_jar: String,
    /// Tous les .jar nécessaires, dans l'ordre du classpath.
    pub classpath: Vec<String>,
    /// Où TAMGA a trouvé comment le programme démarre (« /usr/bin/outil », « manifeste »…).
    pub found_in: String,
    /// Dossier du programme.
    pub app_dir: String,
    pub min_version: u32,
    pub gui: bool,
    /// Fichiers du programme qui ne sont pas dans des .jar (réglages, images, .so…).
    pub extra_files: usize,
    /// Dont bibliothèques natives (.so).
    pub native_libs: usize,
}

/// Résultat de l'extraction.
#[derive(Clone, Debug, Serialize)]
pub struct Extracted {
    pub path: String,
    pub size: u64,
    /// Nombre de .jar réunis.
    pub jars: usize,
    pub main_class: String,
    pub min_version: u32,
    pub warnings: Vec<String>,
}

/// Fichiers d'un Java inclus (pas ceux du programme).
fn is_runtime(p: &str) -> bool {
    p.contains("/lib/jvm/")
        || p.split('/').any(|s| s == "jre" || s == "runtime" || s.starts_with("jdk") || s.starts_with("jre-") || s.starts_with("jre1"))
}

/// Fichiers propres aux installateurs (désinstallateurs, réglages d'install4j…).
fn is_installer_file(p: &str) -> bool {
    let b = basename(p).to_ascii_lowercase();
    p.split('/').any(|s| s == "Uninstaller" || s == ".install4j") || b.starts_with("uninstall")
}

/// .jar à écarter d'office (désinstallateurs). Ceux d'install4j (i4jruntime.jar…) restent
/// utilisables s'ils sont cités par le lanceur.
fn is_uninstaller_jar(p: &str) -> bool {
    p.split('/').any(|s| s == "Uninstaller") || basename(p).to_ascii_lowercase().starts_with("uninstall")
}

fn is_class_name(t: &str) -> bool {
    let parts: Vec<&str> = t.split('.').collect();
    parts.len() >= 2
        && !t.ends_with(".jar")
        && !t.contains('/')
        && parts.iter().all(|s| {
            let mut c = s.chars();
            matches!(c.next(), Some(ch) if ch.is_ascii_alphabetic() || ch == '_' || ch == '$') && c.all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '$')
        })
        // Dernier élément = nom de classe (commence le plus souvent par une majuscule).
        && parts.last().map(|l| l.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false)).unwrap_or(false)
}

/// Découpe une ligne de shell en mots (guillemets simples et doubles retirés).
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut q: Option<char> = None;
    let mut any = false;
    for c in line.chars() {
        match (q, c) {
            (Some(x), c) if c == x => q = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => {
                q = Some(c);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() || any {
                    out.push(std::mem::take(&mut cur));
                }
                any = false;
            }
            (None, '#') if cur.is_empty() && !any => break,
            (None, c) => cur.push(c),
        }
    }
    if !cur.is_empty() || any {
        out.push(cur);
    }
    out
}

/// Retire les variables d'un chemin (« $APP_HOME/lib/x.jar » → « lib/x.jar »).
fn strip_vars(p: &str) -> String {
    let mut s = p.to_string();
    while let Some(i) = s.find('$') {
        let rest = &s[i + 1..];
        let end = if let Some(r) = rest.strip_prefix('{') {
            r.find('}').map(|j| j + 2).unwrap_or(rest.len())
        } else {
            rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len())
        };
        s.replace_range(i..i + 1 + end, "");
    }
    s.trim_start_matches(['/', '.']).trim_start_matches('/').to_string()
}

struct Ctx<'a> {
    jars: &'a [String],
    vars: HashMap<String, Vec<String>>,
}

impl Ctx<'_> {
    /// Un élément de classpath (avec variables, « lib/* », plusieurs séparés par « : »).
    fn resolve(&self, t: &str, depth: u32) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for part in t.split([':', ';']).filter(|s| !s.is_empty()) {
            let bare = part.trim_start_matches('$').trim_start_matches('{').trim_end_matches('}');
            // Une variable seule : sa valeur, prise dans le script.
            if part.starts_with('$') && bare.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                if depth < 4 {
                    for v in self.vars.get(bare).cloned().unwrap_or_default() {
                        for j in self.resolve(&v, depth + 1) {
                            if !out.contains(&j) {
                                out.push(j);
                            }
                        }
                    }
                }
                continue;
            }
            let p = strip_vars(part);
            let found: Vec<String> = if p.ends_with('*') {
                let dir = p.trim_end_matches('*').trim_end_matches('/');
                let mut v: Vec<String> = self.jars.iter().filter(|j| parent(j).map(|d| d == dir || d.ends_with(&format!("/{dir}")) || dir.is_empty()).unwrap_or(false)).cloned().collect();
                v.sort();
                v
            } else if p.to_ascii_lowercase().ends_with(".jar") {
                let exact: Vec<String> = self.jars.iter().filter(|j| **j == p || j.ends_with(&format!("/{p}"))).cloned().collect();
                if exact.is_empty() {
                    self.jars.iter().filter(|j| basename(j) == basename(&p)).take(1).cloned().collect()
                } else {
                    exact.into_iter().take(1).collect()
                }
            } else {
                vec![]
            };
            for j in found {
                if !out.contains(&j) {
                    out.push(j);
                }
            }
        }
        out
    }
}

/// Ce qu'un lanceur (script) dit du démarrage : .jar principal, classpath, classe.
#[derive(Default)]
struct Launch {
    main_class: String,
    main_jar: String,
    classpath: Vec<String>,
}

fn parse_script(text: &str, jars: &[String]) -> Option<Launch> {
    // Lignes coupées par « \ » remises bout à bout.
    let joined = text.replace("\\\r\n", " ").replace("\\\n", " ");
    let mut vars: HashMap<String, Vec<String>> = HashMap::new();
    // Fonctions qui ajoutent leurs paramètres à une variable, comme dans les lanceurs
    // d'install4j : add_class_path() { local_classpath="$local_classpath${local_classpath:+:}${1}${2}" }
    let mut appenders: HashMap<String, String> = HashMap::new();
    let mut func: Option<String> = None;
    for line in joined.lines() {
        let l = line.trim();
        if let Some(name) = l.split_once("()").map(|(n, _)| n.trim().trim_start_matches("function ").trim()).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) {
            func = Some(name.to_string());
            continue;
        }
        if l == "}" {
            func = None;
            continue;
        }
        if let (Some(f), Some((k, v))) = (&func, l.split_once('=')) {
            let k = k.trim().trim_start_matches("local ").trim();
            if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && (v.contains("${1}") || v.contains("$1")) && v.contains(&format!("${k}")) {
                appenders.insert(f.clone(), k.to_string());
            }
        }
    }
    for line in joined.lines() {
        let w = words(line);
        if let Some(var) = w.first().and_then(|f| appenders.get(f)) {
            vars.entry(var.clone()).or_default().push(w[1..].concat());
        }
        let l = line.trim().trim_start_matches("export ").trim();
        if let Some((k, v)) = l.split_once('=') {
            if !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                let w = words(v);
                if let Some(first) = w.first() {
                    vars.entry(k.to_string()).or_default().push(first.clone());
                }
            }
        }
    }
    let ctx = Ctx { jars, vars };
    let mut best: Option<Launch> = None;
    for line in joined.lines() {
        let w = words(line);
        let mut l = Launch::default();
        let mut i = 0;
        let mut seen_cp = false;
        while i < w.len() {
            let t = w[i].as_str();
            match t {
                "-jar" if i + 1 < w.len() => {
                    if let Some(j) = ctx.resolve(&w[i + 1], 0).into_iter().next() {
                        l.main_jar = j;
                    }
                    i += 1;
                }
                "-cp" | "-classpath" | "--class-path" if i + 1 < w.len() => {
                    l.classpath.extend(ctx.resolve(&w[i + 1], 0));
                    seen_cp = true;
                    i += 1;
                }
                // install4j : « … UnixLauncher launch 0 … com.exemple.Main "$@" ».
                _ if seen_cp && l.main_class.is_empty() && is_class_name(t) && !t.starts_with("com.install4j.runtime.launcher.") => {
                    l.main_class = t.to_string();
                }
                _ => {}
            }
            i += 1;
        }
        if !l.main_jar.is_empty() || (!l.main_class.is_empty() && !l.classpath.is_empty()) || (seen_cp && !l.classpath.is_empty()) {
            let score = |x: &Launch| (!x.main_class.is_empty()) as u8 * 2 + (!x.main_jar.is_empty()) as u8 * 2 + (!x.classpath.is_empty()) as u8;
            if best.as_ref().map(|b| score(&l) > score(b)).unwrap_or(true) {
                best = Some(l);
            }
        }
    }
    best
}

/// Configuration d'un programme fait avec jpackage (lib/app/<nom>.cfg).
fn parse_jpackage(text: &str, cfg_path: &str, jars: &[String]) -> Option<Launch> {
    let app_dir = parent(cfg_path).unwrap_or("");
    let mut l = Launch::default();
    for line in text.lines() {
        let line = line.trim();
        let Some((k, v)) = line.split_once('=') else { continue };
        let v = v.trim().replace("$APPDIR", app_dir).replace("$ROOTDIR", parent(parent(app_dir).unwrap_or("")).unwrap_or(""));
        match k.trim() {
            "app.mainclass" => l.main_class = v.rsplit('/').next().unwrap_or(&v).to_string(),
            "app.mainjar" => l.main_jar = jars.iter().find(|j| j.ends_with(&format!("/{}", basename(&v))) || **j == v.trim_start_matches('/')).cloned().unwrap_or_default(),
            "app.classpath" => {
                for p in v.split([':', ';']) {
                    let p = p.trim_start_matches('/');
                    if let Some(j) = jars.iter().find(|j| **j == p || j.ends_with(&format!("/{}", basename(p)))) {
                        if !l.classpath.contains(j) {
                            l.classpath.push(j.clone());
                        }
                    }
                }
            }
            _ => {}
        }
    }
    (!l.main_class.is_empty() || !l.main_jar.is_empty()).then_some(l)
}

fn read_text(tree: &Tree, path: &str, max: u64) -> Option<String> {
    let e = tree.get(path)?;
    let Kind::File(b) = &e.kind else { return None };
    if b.size > max {
        return None;
    }
    tree.store.read_all(b).ok().map(|d| String::from_utf8_lossy(&d).to_string())
}

fn jar_scan(tree: &Tree, path: &str) -> Option<crate::java::Scan> {
    let e = tree.get(path)?;
    let Kind::File(b) = &e.kind else { return None };
    tree.store.open(b).ok().and_then(|f| crate::java::scan_reader(f).ok())
}

/// Trouve le programme Java d'un paquet (s'il y en a un).
pub fn find(pkg: &Package) -> Option<JavaApp> {
    let tree = &pkg.tree;
    let jars: Vec<String> = tree
        .entries
        .iter()
        .filter(|(p, e)| e.is_file() && p.to_ascii_lowercase().ends_with(".jar") && !is_runtime(p) && !is_uninstaller_jar(p))
        .map(|(p, _)| p.clone())
        .collect();
    if jars.is_empty() {
        return None;
    }
    // 1. Lanceurs : scripts exécutables et configurations jpackage.
    let name = pkg.meta.name.to_ascii_lowercase();
    let mut launches: Vec<(u8, String, Launch)> = Vec::new();
    for (p, e) in tree.entries.iter() {
        if !e.is_file() || is_runtime(p) || p.starts_with("usr/share/doc/") {
            continue;
        }
        let b = basename(p).to_ascii_lowercase();
        let is_cfg = p.contains("lib/app/") && b.ends_with(".cfg");
        let exec = e.mode & 0o111 != 0 || b.ends_with(".sh");
        if !is_cfg && !exec {
            continue;
        }
        let Some(text) = read_text(tree, p, 512 * 1024) else { continue };
        let l = if is_cfg {
            parse_jpackage(&text, p, &jars)
        } else if text.starts_with("#!") {
            parse_script(&text, &jars)
        } else {
            None
        };
        if let Some(l) = l {
            // On préfère la commande qui porte le nom du paquet, puis celles de /usr/bin.
            let prio = if b.trim_end_matches(".sh") == name { 0 } else if p.starts_with("usr/bin/") { 1 } else if is_cfg { 2 } else { 3 };
            launches.push((prio, format!("/{p}"), l));
        }
    }
    launches.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let (found_in, mut l) = match launches.into_iter().next() {
        Some((_, f, l)) => (f, l),
        None => ("manifeste / manifest".to_string(), Launch::default()),
    };
    // 2. Le .jar principal et sa classe de démarrage (manifeste).
    let mut scans: HashMap<String, crate::java::Scan> = HashMap::new();
    if l.main_jar.is_empty() && l.main_class.is_empty() {
        // Pas de lanceur : un .jar dont le manifeste indique une classe de démarrage.
        let mut cands: Vec<(u8, u64, String)> = Vec::new();
        for j in &jars {
            if let Some(s) = jar_scan(tree, j) {
                if s.manifest.get("Main-Class").map(|m| !m.trim().is_empty()).unwrap_or(false) {
                    let stem = basename(j).to_ascii_lowercase();
                    let named = stem.starts_with(&name) || name.starts_with(stem.split(['-', '_', '.']).next().unwrap_or(""));
                    cands.push((if named { 0 } else { 1 }, u64::MAX - tree.get(j).map(|e| e.size()).unwrap_or(0), j.clone()));
                }
                scans.insert(j.clone(), s);
            }
        }
        cands.sort();
        l.main_jar = cands.first()?.2.clone();
    }
    if !l.main_jar.is_empty() {
        if !scans.contains_key(&l.main_jar) {
            if let Some(s) = jar_scan(tree, &l.main_jar) {
                scans.insert(l.main_jar.clone(), s);
            }
        }
        let s = scans.get(&l.main_jar)?;
        if l.main_class.is_empty() {
            l.main_class = s.manifest.get("Main-Class").cloned().unwrap_or_default().trim().to_string();
        }
        // Class-Path du manifeste : chemins relatifs au .jar principal.
        let dir = parent(&l.main_jar).unwrap_or("").to_string();
        let mut cp = vec![l.main_jar.clone()];
        if let Some(mcp) = s.manifest.get("Class-Path") {
            for c in mcp.split_whitespace() {
                let rel = crate::tree::normalize(&if dir.is_empty() { c.to_string() } else { format!("{dir}/{c}") }).unwrap_or_default();
                if let Some(j) = jars.iter().find(|j| **j == rel) {
                    cp.push(j.clone());
                }
            }
        }
        for c in std::mem::take(&mut l.classpath) {
            if !cp.contains(&c) {
                cp.push(c);
            }
        }
        l.classpath = cp;
    }
    if l.main_class.is_empty() {
        return None;
    }
    // 3. Classpath inconnu : les .jar du dossier de celui qui contient la classe de démarrage.
    let class_file = format!("{}.class", l.main_class.replace('.', "/"));
    if l.classpath.is_empty() {
        let owner = jars.iter().find(|j| {
            let Some(Kind::File(b)) = tree.get(j).map(|e| &e.kind) else { return false };
            tree.store.open(b).ok().and_then(|f| zip::ZipArchive::new(f).ok()).map(|mut z| z.by_name(&class_file).is_ok()).unwrap_or(false)
        })?;
        let dir = parent(owner).unwrap_or("").to_string();
        l.classpath = std::iter::once(owner.clone()).chain(jars.iter().filter(|j| *j != owner && parent(j).unwrap_or("").starts_with(&dir)).cloned()).collect();
    }
    if l.main_jar.is_empty() {
        l.main_jar = l.classpath.first().cloned().unwrap_or_default();
    }
    // Dossier du programme : le parent commun des .jar (« …/lib » → son parent).
    let mut app_dir = parent(&l.main_jar).unwrap_or("").to_string();
    for c in &l.classpath {
        while !c.starts_with(&format!("{app_dir}/")) && !app_dir.is_empty() {
            app_dir = parent(&app_dir).unwrap_or("").to_string();
        }
    }
    if basename(&app_dir) == "lib" || basename(&app_dir) == "app" {
        app_dir = parent(&app_dir).unwrap_or("").to_string();
    }
    if app_dir == "usr/share/java" || app_dir == "usr/share" || app_dir == "usr/lib" {
        app_dir = parent(&l.main_jar).unwrap_or("").to_string();
    }
    // Version de Java et fenêtres : d'après les .jar réunis.
    let mut min_version = 8;
    let mut gui = false;
    for c in &l.classpath {
        if !scans.contains_key(c) {
            if let Some(s) = jar_scan(tree, c) {
                scans.insert(c.clone(), s);
            }
        }
        if let Some(s) = scans.get(c) {
            min_version = min_version.max(s.min_version);
            gui |= s.gui;
        }
    }
    let (mut extra_files, mut native_libs) = (0, 0);
    if !app_dir.is_empty() && app_dir != "usr" && app_dir != "opt" {
        for (p, e) in tree.entries.iter() {
            if !e.is_file() || !p.starts_with(&format!("{app_dir}/")) || is_runtime(p) || is_installer_file(p) || p.to_ascii_lowercase().ends_with(".jar") {
                continue;
            }
            let b = basename(p).to_ascii_lowercase();
            let doc = ["readme", "license", "licence", "copying", "changelog", "notice"].iter().any(|d| b.starts_with(d)) || b.ends_with(".html") || b.ends_with(".desktop");
            let script = e.mode & 0o111 != 0 && read_text(tree, p, 4096).map(|t| t.starts_with("#!")).unwrap_or(false);
            if doc || script || p.contains("lib/app/") {
                continue;
            }
            extra_files += 1;
            if b.ends_with(".so") || b.contains(".so.") {
                native_libs += 1;
            }
        }
    }
    crate::vlog!("java", "programme Java trouvé ({found_in}) : {} — {} .jar, Java ≥ {min_version}, {} fichier(s) hors .jar", l.main_class, l.classpath.len(), extra_files);
    Some(JavaApp { main_class: l.main_class, main_jar: l.main_jar, classpath: l.classpath, found_in, app_dir, min_version, gui, extra_files, native_libs })
}

fn is_signature(name: &str) -> bool {
    let u = name.to_ascii_uppercase();
    u.starts_with("META-INF/") && !u[9..].contains('/') && (u.ends_with(".SF") || u.ends_with(".RSA") || u.ends_with(".DSA") || u.ends_with(".EC") || u[9..].starts_with("SIG-"))
}

/// Ligne de manifeste coupée à 72 octets, comme le veut le format.
fn manifest_line(key: &str, value: &str) -> String {
    let full = format!("{key}: {value}");
    let bytes = full.as_bytes();
    let mut out = String::new();
    let mut start = 0;
    let mut first = true;
    while start < bytes.len() {
        let max = if first { 72 } else { 71 };
        let mut end = (start + max).min(bytes.len());
        while end < bytes.len() && !full.is_char_boundary(end) {
            end -= 1;
        }
        if !first {
            out.push(' ');
        }
        out.push_str(&full[start..end]);
        out.push_str("\r\n");
        start = end;
        first = false;
    }
    out
}

/// Écrit le programme dans un seul .jar (`out` : dossier ou fichier .jar).
pub fn extract(pkg: &Package, app: &JavaApp, out: &Path) -> Result<Extracted> {
    let tree = &pkg.tree;
    let id = crate::java::tech_name(&pkg.meta.name);
    let file = if out.extension().map(|e| e.eq_ignore_ascii_case("jar")).unwrap_or(false) {
        out.to_path_buf()
    } else {
        std::fs::create_dir_all(out)?;
        out.join(format!("{}-{}.jar", if id.is_empty() { "programme" } else { &id }, pkg.meta.version))
    };
    let mut warnings = Vec::new();
    let blob = |p: &str| -> Result<crate::tree::Blob> {
        match tree.get(p).map(|e| &e.kind) {
            Some(Kind::File(b)) => Ok(b.clone()),
            _ => bail!("fichier introuvable dans le paquet : /{p}"),
        }
    };
    let main_scan = jar_scan(tree, &app.main_jar).context("err.jar_invalid")?;
    let main_mc = main_scan.manifest.get("Main-Class").map(|s| s.trim().to_string()).unwrap_or_default();
    let jars_merged;
    if app.classpath.len() == 1 && main_mc == app.main_class {
        // Le .jar se lance déjà tout seul : copié tel quel (signatures comprises).
        let b = blob(&app.main_jar)?;
        let mut src = tree.store.open(&b)?;
        let mut dst = std::fs::File::create(&file).with_context(|| format!("création de {}", file.display()))?;
        std::io::copy(&mut src, &mut dst)?;
        jars_merged = 1;
    } else {
        let mut w = zip::ZipWriter::new(std::fs::File::create(&file).with_context(|| format!("création de {}", file.display()))?);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut manifest = String::new();
        manifest.push_str("Manifest-Version: 1.0\r\n");
        manifest.push_str(&manifest_line("Main-Class", &app.main_class));
        manifest.push_str(&manifest_line("Created-By", &format!("TAMGA {}", crate::TAMGA_VERSION)));
        manifest.push_str(&manifest_line("Implementation-Title", &pkg.meta.name));
        manifest.push_str(&manifest_line("Implementation-Version", &pkg.meta.version));
        for k in ["Add-Opens", "Add-Exports", "Enable-Native-Access", "Launcher-Agent-Class", "SplashScreen-Image"] {
            if let Some(v) = main_scan.manifest.get(k) {
                manifest.push_str(&manifest_line(k, v.trim()));
            }
        }
        let mut multi_release = false;
        let mut seen: HashSet<String> = HashSet::new();
        let mut services: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut signed = false;
        let mut dups = 0usize;
        // Le manifeste d'abord (après lecture de « Multi-Release » des .jar réunis).
        for c in &app.classpath {
            if let Some(s) = jar_scan(tree, c) {
                if s.manifest.get("Multi-Release").map(|v| v.trim().eq_ignore_ascii_case("true")).unwrap_or(false) {
                    multi_release = true;
                }
            }
        }
        if multi_release {
            manifest.push_str("Multi-Release: true\r\n");
        }
        manifest.push_str("\r\n");
        w.add_directory("META-INF/", opts)?;
        seen.insert("META-INF/".into());
        w.start_file("META-INF/MANIFEST.MF", opts)?;
        w.write_all(manifest.as_bytes())?;
        seen.insert("META-INF/MANIFEST.MF".into());
        let mut count = 0;
        for c in &app.classpath {
            let b = blob(c)?;
            let f = tree.store.open(&b)?;
            let Ok(mut za) = zip::ZipArchive::new(f) else {
                warnings.push("warn.jar_skipped".into());
                continue;
            };
            count += 1;
            for i in 0..za.len() {
                let name = za.by_index_raw(i)?.name().to_string();
                if name.eq_ignore_ascii_case("META-INF/MANIFEST.MF") || name.eq_ignore_ascii_case("META-INF/INDEX.LIST") {
                    continue;
                }
                if is_signature(&name) {
                    signed = true;
                    continue;
                }
                if name.ends_with('/') {
                    if seen.insert(name.clone()) {
                        w.add_directory(name.trim_end_matches('/'), opts)?;
                    }
                    continue;
                }
                if name.starts_with("META-INF/services/") {
                    let mut e = za.by_index(i)?;
                    let mut text = String::new();
                    let _ = e.read_to_string(&mut text);
                    let list = services.entry(name).or_default();
                    for line in text.lines().map(|l| l.split('#').next().unwrap_or("").trim()).filter(|l| !l.is_empty()) {
                        if !list.iter().any(|x| x == line) {
                            list.push(line.to_string());
                        }
                    }
                    continue;
                }
                if !seen.insert(name.clone()) {
                    dups += 1;
                    continue;
                }
                let e = za.by_index_raw(i)?;
                w.raw_copy_file(e)?;
            }
        }
        for (name, list) in services {
            w.start_file(name, opts)?;
            w.write_all((list.join("\n") + "\n").as_bytes())?;
        }
        w.finish()?;
        jars_merged = count;
        if signed {
            warnings.push("warn.jar_unsigned".into());
        }
        crate::vlog!("java", "{count} .jar réunis dans {} ({dups} doublon(s) ignoré(s))", file.display());
    }
    if app.extra_files > 0 {
        warnings.push("warn.jar_extra_files".into());
    }
    if app.native_libs > 0 {
        warnings.push("warn.jar_native".into());
    }
    let size = std::fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
    Ok(Extracted { path: file.to_string_lossy().to_string(), size, jars: jars_merged, main_class: app.main_class.clone(), min_version: app.min_version, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_parsing() {
        let jars: Vec<String> = ["opt/app/lib/app-1.0.jar", "opt/app/lib/dep.jar", "opt/app/lib/other.jar", "usr/share/x/x.jar"].iter().map(|s| s.to_string()).collect();
        // Script de Gradle.
        let gradle = "#!/bin/sh\nAPP_HOME=$(cd ..)\nCLASSPATH=$APP_HOME/lib/app-1.0.jar:$APP_HOME/lib/dep.jar\nset -- \\\n  -classpath \"$CLASSPATH\" \\\n  com.example.Main \\\n  \"$@\"\nexec \"$JAVACMD\" \"$@\"\n";
        let l = parse_script(gradle, &jars).unwrap();
        assert_eq!(l.main_class, "com.example.Main");
        assert_eq!(l.classpath, vec!["opt/app/lib/app-1.0.jar", "opt/app/lib/dep.jar"]);
        // Lanceur « -jar ».
        let tamga = "#!/bin/sh\nAPP_DIR=\"/usr/share/x\"\nexec \"$JAVA\" $JAVA_OPTS -jar \"$APP_DIR/x.jar\" \"$@\"\n";
        assert_eq!(parse_script(tamga, &jars).unwrap().main_jar, "usr/share/x/x.jar");
        // Joker « lib/* ».
        let star = "#!/bin/sh\njava -Xmx1g -cp \"/opt/app/lib/*\" org.demo.App\n";
        let l = parse_script(star, &jars).unwrap();
        assert_eq!(l.main_class, "org.demo.App");
        assert_eq!(l.classpath.len(), 3);
        // Lanceur d'install4j : classpath construit par une fonction.
        let jars2: Vec<String> = ["opt/i/.install4j/i4jruntime.jar", "opt/i/lib/a.jar", "opt/i/lib/b.jar", "opt/i/lib/eclipse/c.jar", "opt/i/bin/app.jar"].iter().map(|s| s.to_string()).collect();
        let i4j = "#!/bin/sh\nadd_class_path() {\n  if [ -n \"$1\" ]; then\n    local_classpath=\"$local_classpath${local_classpath:+:}${1}${2}\"\n  fi\n}\nlocal_classpath=\"\"\ni4j_classpath=\"$app_home/.install4j/i4jruntime.jar\"\nadd_class_path \"$i4j_classpath\"\nadd_class_path \"$app_home/lib\" \"/*\"\nadd_class_path \"$app_home/bin/app.jar\"\n$INSTALL4J_JAVA_PREFIX exec \"$app_java_home/bin/java\" \"-Xmx256m\" -classpath \"$local_classpath\" install4j.com.install4j.Install4JApplication  \"$@\"\n";
        let l = parse_script(i4j, &jars2).unwrap();
        assert_eq!(l.main_class, "install4j.com.install4j.Install4JApplication");
        assert_eq!(l.classpath, vec!["opt/i/.install4j/i4jruntime.jar", "opt/i/lib/a.jar", "opt/i/lib/b.jar", "opt/i/bin/app.jar"]);
        assert!(is_class_name("com.example.Main") && !is_class_name("-Dfoo.bar=1") && !is_class_name("lib.jar") && !is_class_name("java.awt"));
        assert_eq!(strip_vars("${APP_HOME}/lib/x.jar"), "lib/x.jar");
        let m = manifest_line("Add-Opens", &"java.base/java.lang ".repeat(10));
        assert!(m.lines().all(|l| l.len() <= 72));
    }
}
