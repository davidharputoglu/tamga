//! Recette d'un code source : TAMGA lit les fichiers du projet pour savoir comment le fabriquer et
//! l'installer (autotools, CMake, Meson, Makefile, Python, npm, Electron, Cargo, Go, qmake, SCons,
//! Gradle, Maven), son nom, sa version et les outils qu'il faut. Pour un projet qu'il ne reconnaît
//! pas, il reprend les commandes écrites dans INSTALL, README, BUILDING…
//!
//! Recipe of a source tree: TAMGA reads the project's files to know how to build and install it, its
//! name, its version and the tools it needs; for unknown projects, it takes the commands written in
//! INSTALL, README, BUILDING…

use crate::distro::which;
use serde::Serialize;
use std::path::Path;

/// Une commande trouvée dans la documentation du projet.
#[derive(Clone, Debug, Serialize, serde::Deserialize, PartialEq)]
pub struct Hint {
    /// Fichier où elle est écrite (« README.md »).
    pub file: String,
    pub command: String,
}

/// Ce que TAMGA a compris d'un projet.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Recipe {
    /// « autotools », « cmake », « meson », « make », « python », « node », « electron », « rust », « go »,
    /// « qmake », « scons », « gradle », « maven », « docs » (commandes de la documentation), « unknown ».
    pub kind: String,
    pub name: Option<String>,
    pub version: Option<String>,
    /// Fabrication, en tant qu'utilisateur (peut être vide).
    pub build: String,
    /// Installation, dans la copie du système mise à l'écart. Vide pour Java (le .jar est repris tel quel).
    pub install: String,
    /// Java : fichier fabriqué à ouvrir ensuite comme un .jar (motif : « build/libs/*.jar »).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artifact: Option<String>,
    /// Outils nécessaires (« cmake », « qmake6|qmake-qt5|qmake » : l'un des trois).
    pub tools: Vec<String>,
    /// Ceux qui manquent sur cet ordinateur.
    pub missing: Vec<String>,
    /// Commandes trouvées dans la documentation.
    pub hints: Vec<Hint>,
    /// Lignes d'installation de paquets du système trouvées dans la documentation (apt, dnf, pacman…).
    pub system_hints: Vec<Hint>,
    /// Fichiers du projet lus (CMakeLists.txt, package.json…), et fichiers d'empaquetage présents
    /// (debian/control, *.spec, PKGBUILD).
    pub files: Vec<String>,
    /// Python : modules demandés (requirements.txt, pyproject.toml).
    pub python_requires: Vec<String>,
}

const DOCS: &[&str] = &[
    "INSTALL", "INSTALL.md", "INSTALL.txt", "INSTALL.rst", "BUILDING", "BUILDING.md", "BUILD.md", "COMPILING.md", "README", "README.md",
    "README.rst", "README.txt", "readme.md", "docs/INSTALL.md", "docs/BUILDING.md", "docs/building.md", "doc/INSTALL.md",
];

fn read(dir: &Path, f: &str) -> Option<String> {
    let p = dir.join(f);
    let m = std::fs::metadata(&p).ok()?;
    if !m.is_file() || m.len() > 2 * 1024 * 1024 {
        return None;
    }
    std::fs::read(&p).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

fn unquote(s: &str) -> String {
    s.trim().trim_matches(|c| c == '"' || c == '\'' || c == '[' || c == ']').trim().to_string()
}

/// Valeur d'une clé dans une section d'un fichier TOML simple (« [package] name = "x" »).
pub fn toml_value(text: &str, section: &str, key: &str) -> Option<String> {
    let mut cur = String::new();
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            cur = l.trim_matches(|c| c == '[' || c == ']').trim().to_string();
            continue;
        }
        if cur != section {
            continue;
        }
        if let Some((k, v)) = l.split_once('=') {
            if k.trim() == key {
                let v = v.split(" #").next().unwrap_or(v).trim();
                if v.starts_with('"') || v.starts_with('\'') {
                    return Some(unquote(v)).filter(|s| !s.is_empty());
                }
            }
        }
    }
    None
}

/// Noms des [[bin]] d'un Cargo.toml.
fn cargo_bins(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_bin = false;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('[') {
            in_bin = l == "[[bin]]";
            continue;
        }
        if in_bin {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == "name" {
                    out.push(unquote(v));
                }
            }
        }
    }
    out
}

/// « project(Nom VERSION 1.2.3 LANGUAGES C) » dans CMakeLists.txt.
fn cmake_project(text: &str) -> (Option<String>, Option<String>) {
    let low = text.to_lowercase();
    let Some(i) = low.find("project(") else { return (None, None) };
    let rest = &text[i + 8..];
    let inner = rest.split(')').next().unwrap_or("");
    let toks: Vec<&str> = inner.split_whitespace().collect();
    let name = toks.first().map(|s| unquote(s)).filter(|s| !s.is_empty() && !s.starts_with('$'));
    let version = toks.iter().position(|t| t.eq_ignore_ascii_case("VERSION")).and_then(|k| toks.get(k + 1)).map(|s| unquote(s)).filter(|s| s.chars().next().is_some_and(|c| c.is_ascii_digit()));
    (name, version)
}

/// « project('nom', 'c', version : '1.2.3') » dans meson.build.
fn meson_project(text: &str) -> (Option<String>, Option<String>) {
    let Some(i) = text.find("project(") else { return (None, None) };
    let rest = &text[i + 8..];
    let name = rest.split(',').next().map(unquote).filter(|s| !s.is_empty());
    let version = rest.find("version").and_then(|k| {
        let r = &rest[k + 7..];
        let r = r.trim_start().trim_start_matches(':').trim_start();
        let q = r.chars().next()?;
        if q != '\'' && q != '"' {
            return None;
        }
        r[1..].split(q).next().map(str::to_string)
    });
    (name, version)
}

/// « AC_INIT([nom], [1.2.3], …) » dans configure.ac.
fn ac_init(text: &str) -> (Option<String>, Option<String>) {
    let Some(i) = text.find("AC_INIT(") else { return (None, None) };
    let inner = text[i + 8..].split(')').next().unwrap_or("");
    let parts: Vec<String> = inner.split(',').map(unquote).collect();
    let version = parts.get(1).cloned().filter(|v| v.chars().next().is_some_and(|c| c.is_ascii_digit()));
    (parts.first().cloned().filter(|s| !s.is_empty()), version)
}

/// « name='x', version='1.2' » dans setup.py.
fn setup_py(text: &str) -> (Option<String>, Option<String>) {
    let get = |key: &str| -> Option<String> {
        let i = text.find(&format!("{key}="))? + key.len() + 1;
        let r = text[i..].trim_start();
        let q = r.chars().next()?;
        if q != '\'' && q != '"' {
            return None;
        }
        r[1..].split(q).next().map(str::to_string)
    };
    (get("name"), get("version"))
}

/// Noms des modules Python d'une liste (« requests>=2.0 », « Pillow[extra] ; python_version<'3.12' »).
fn python_names<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut out = Vec::new();
    for l in lines {
        let l = l.split('#').next().unwrap_or("").trim().trim_matches(|c| c == '"' || c == '\'' || c == ',').trim();
        if l.is_empty() || l.starts_with('-') || l.contains("://") {
            continue;
        }
        let name: String = l.chars().take_while(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c)).collect();
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Dépendances de [project] dans pyproject.toml (« dependencies = [ "a>=1", "b" ] »).
fn pyproject_deps(text: &str) -> Vec<String> {
    let mut section = String::new();
    let mut inside = false;
    let mut items = Vec::new();
    for line in text.lines() {
        let l = line.trim();
        if !inside && l.starts_with('[') {
            section = l.trim_matches(|c| c == '[' || c == ']').to_string();
            continue;
        }
        if section != "project" {
            continue;
        }
        if !inside && l.starts_with("dependencies") && l.contains('=') {
            let after = l.split_once('=').unwrap().1.trim().trim_start_matches('[');
            inside = !after.contains(']');
            items.extend(after.trim_end_matches(']').split(',').map(str::to_string));
            continue;
        }
        if inside {
            if l.starts_with(']') {
                inside = false;
                continue;
            }
            items.extend(l.split(',').map(str::to_string));
        }
    }
    python_names(items.iter().map(String::as_str))
}

/* ------------------------------------------------------------------ documentation */

/// Programmes qui fabriquent ou installent un projet.
const BUILD_WORDS: &[&str] = &[
    "./configure", "configure", "./autogen.sh", "autogen.sh", "autoreconf", "make", "cmake", "meson", "ninja", "npm", "yarn", "pnpm", "npx", "cargo", "go",
    "pip", "pip3", "python", "python3", "qmake", "qmake6", "qmake-qt5", "scons", "gradle", "./gradlew", "mvn", "./install.sh", "./build.sh", "install",
];
/// Gestionnaires de paquets : ces lignes disent quels paquets du système installer avant.
const SYSTEM_WORDS: &[&str] = &["apt", "apt-get", "dnf", "yum", "zypper", "pacman", "emerge", "apk", "brew", "port", "pkg", "xbps-install", "eopkg"];

/// Commandes écrites dans un texte (blocs de code, lignes commençant par « $ » ou indentées).
pub fn doc_commands(text: &str) -> (Vec<String>, Vec<String>) {
    let (mut build, mut system) = (Vec::new(), Vec::new());
    let mut fenced = false;
    for raw in text.lines() {
        let t = raw.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            fenced = !fenced;
            continue;
        }
        let prompt = t.starts_with("$ ") || t.starts_with("% ");
        let indented = raw.starts_with("    ") || raw.starts_with('\t');
        if !(fenced || prompt || indented) {
            continue;
        }
        let mut l = t.trim_start_matches("$ ").trim_start_matches("% ").trim().to_string();
        if l.is_empty() {
            continue;
        }
        for seg in l.clone().split("&&") {
            let s = seg.trim();
            let s = s.strip_prefix("sudo ").unwrap_or(s).trim();
            let first = s.split_whitespace().next().unwrap_or("");
            if SYSTEM_WORDS.contains(&first) && s.split_whitespace().any(|w| w == "install" || w == "-S" || w == "add") {
                if !system.contains(&s.to_string()) {
                    system.push(s.to_string());
                }
                l.clear();
                break;
            }
        }
        if l.is_empty() {
            continue;
        }
        let first = l.trim_start_matches("sudo ").split_whitespace().next().unwrap_or("").to_string();
        let known = BUILD_WORDS.contains(&first.as_str()) || first == "cd" || first == "mkdir" || first.starts_with("./") && first.ends_with(".sh");
        if known && l.len() < 300 && !build.contains(&l) {
            build.push(l);
        }
    }
    (build, system)
}

/// Fabrication et installation tirées des commandes de la documentation. Les « cd » sont suivis : la
/// commande d'installation part du dossier où la fabrication a fini (« cd build && make install »).
pub fn commands_from_docs(lines: &[String]) -> Option<(String, String)> {
    let mut build: Vec<String> = Vec::new();
    let mut dirs: Vec<String> = Vec::new();
    let mut install = None;
    for line in lines {
        for seg in line.split("&&").map(str::trim).filter(|s| !s.is_empty()) {
            let sudo = seg.starts_with("sudo ");
            let s = seg.strip_prefix("sudo ").unwrap_or(seg).trim().to_string();
            let words: Vec<&str> = s.split_whitespace().collect();
            match words.first().copied() {
                Some("git") | Some("wget") | Some("curl") | Some("tar") | Some("unzip") => continue,
                Some("cd") => {
                    let d = words.get(1).copied().unwrap_or("").to_string();
                    // Se placer dans le projet lui-même (« cd projet » après « git clone ») n'a pas de sens ici.
                    if build.is_empty() && dirs.is_empty() && !Path::new(&d).starts_with("build") && d != ".." {
                        continue;
                    }
                    if d == ".." {
                        dirs.pop();
                    } else {
                        dirs.push(d);
                    }
                    build.push(s);
                    continue;
                }
                _ => {}
            }
            let is_install = sudo || words.contains(&"install") && (words[0] == "make" || words[0] == "ninja" || words[0] == "meson" || words[0] == "cmake" || words[0] == "scons") || words[0].contains("install") && words[0].ends_with(".sh");
            if is_install {
                let cd: Vec<String> = dirs.iter().map(|d| format!("cd {d}")).collect();
                install = Some(if cd.is_empty() { s } else { format!("{} && {s}", cd.join(" && ")) });
                break;
            }
            if s.starts_with("mkdir ") && !s.contains(" -p") {
                build.push(s.replacen("mkdir ", "mkdir -p ", 1));
            } else {
                build.push(s);
            }
        }
        if install.is_some() {
            break;
        }
    }
    let install = install?;
    Some((build.join(" && "), install))
}

/* ------------------------------------------------------------------ recette */

fn has(dir: &Path, f: &str) -> bool {
    dir.join(f).exists()
}

/// Lit le projet et trouve comment le fabriquer et l'installer.
pub fn detect(dir: &Path) -> Recipe {
    let mut r = Recipe::default();
    let file = |f: &str, r: &mut Recipe| {
        if has(dir, f) && !r.files.contains(&f.to_string()) {
            r.files.push(f.to_string());
        }
    };
    for f in ["debian/control", "PKGBUILD"] {
        file(f, &mut r);
    }
    if let Ok(rd) = std::fs::read_dir(dir) {
        let mut specs: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".spec")).collect();
        specs.sort();
        r.files.extend(specs);
    }
    // Documentation : commandes, et paquets du système à installer avant.
    for d in DOCS {
        if let Some(text) = read(dir, d) {
            let (b, s) = doc_commands(&text);
            r.hints.extend(b.into_iter().map(|c| Hint { file: d.to_string(), command: c }));
            r.system_hints.extend(s.into_iter().map(|c| Hint { file: d.to_string(), command: c }));
        }
    }
    let tools = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };

    if let Some(conf) = read(dir, "configure.ac").or_else(|| read(dir, "configure.in")) {
        (r.name, r.version) = ac_init(&conf);
    }
    if has(dir, "configure") {
        r.kind = "autotools".into();
        r.files.push("configure".into());
        let conf = read(dir, "configure").unwrap_or_default();
        if r.version.is_none() {
            r.version = conf.find("PACKAGE_VERSION='").and_then(|i| conf[i + 17..].split('\'').next()).map(str::to_string).filter(|v| !v.is_empty());
        }
        if r.name.is_none() {
            r.name = conf.find("PACKAGE_TARNAME='").and_then(|i| conf[i + 17..].split('\'').next()).map(str::to_string).filter(|v| !v.is_empty());
        }
        r.build = "sh ./configure --prefix=/usr && make".into();
        r.install = "make install".into();
        r.tools = tools(&["make", "cc"]);
    } else if has(dir, "configure.ac") || has(dir, "configure.in") {
        r.kind = "autotools".into();
        file("configure.ac", &mut r);
        let gen = if has(dir, "autogen.sh") { "NOCONFIGURE=1 sh ./autogen.sh" } else { "autoreconf -fi" };
        r.build = format!("{gen} && sh ./configure --prefix=/usr && make");
        r.install = "make install".into();
        r.tools = tools(&["autoreconf", "automake", "libtoolize", "make", "cc"]);
    } else if let Some(t) = read(dir, "CMakeLists.txt") {
        r.kind = "cmake".into();
        r.files.push("CMakeLists.txt".into());
        (r.name, r.version) = cmake_project(&t);
        r.build = "cmake -B build -DCMAKE_INSTALL_PREFIX=/usr -DCMAKE_BUILD_TYPE=Release && cmake --build build".into();
        r.install = "cmake --install build".into();
        r.tools = tools(&["cmake", "make", "cc"]);
    } else if let Some(t) = read(dir, "meson.build") {
        r.kind = "meson".into();
        r.files.push("meson.build".into());
        (r.name, r.version) = meson_project(&t);
        r.build = "meson setup build --prefix=/usr --buildtype=release && meson compile -C build".into();
        r.install = "meson install -C build".into();
        r.tools = tools(&["meson", "ninja"]);
    } else if let Some(t) = read(dir, "Cargo.toml") {
        r.files.push("Cargo.toml".into());
        r.name = toml_value(&t, "package", "name");
        r.version = toml_value(&t, "package", "version");
        let mut bins = cargo_bins(&t);
        if bins.is_empty() && has(dir, "src/main.rs") {
            bins.extend(r.name.clone());
        }
        if let Ok(rd) = std::fs::read_dir(dir.join("src/bin")) {
            let mut extra: Vec<String> = rd.flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".rs").map(str::to_string)).collect();
            extra.sort();
            for b in extra {
                if !bins.contains(&b) {
                    bins.push(b);
                }
            }
        }
        if !bins.is_empty() {
            r.kind = "rust".into();
            r.build = if has(dir, "Cargo.lock") { "cargo build --release --locked".into() } else { "cargo build --release".into() };
            r.install = bins.iter().map(|b| format!("install -Dm755 target/release/{b} /usr/bin/{b}")).collect::<Vec<_>>().join(" && ");
            r.tools = tools(&["cargo", "cc"]);
        }
    } else if let Some(t) = read(dir, "go.mod") {
        r.files.push("go.mod".into());
        let module = t.lines().find_map(|l| l.trim().strip_prefix("module ")).map(|m| m.trim().trim_matches('"').to_string()).unwrap_or_default();
        let mut segs: Vec<&str> = module.split('/').collect();
        if segs.len() > 1 && segs.last().is_some_and(|s| s.starts_with('v') && s[1..].chars().all(|c| c.is_ascii_digit())) {
            segs.pop();
        }
        r.name = segs.last().map(|s| s.to_string()).filter(|s| !s.is_empty());
        let root_main = std::fs::read_dir(dir).map(|rd| rd.flatten().any(|e| e.file_name().to_string_lossy().ends_with(".go") && std::fs::read_to_string(e.path()).is_ok_and(|s| s.contains("package main")))).unwrap_or(false);
        r.kind = "go".into();
        r.tools = tools(&["go"]);
        if root_main {
            let n = r.name.clone().unwrap_or_else(|| "programme".into());
            r.build = format!("mkdir -p .tamga/bin && go build -trimpath -o .tamga/bin/{n} .");
        } else if dir.join("cmd").is_dir() {
            r.build = "mkdir -p .tamga/bin && go build -trimpath -o .tamga/bin/ ./cmd/...".into();
        } else {
            r.kind = String::new();
        }
        if !r.kind.is_empty() {
            r.install = "install -Dm755 -t /usr/bin .tamga/bin/*".into();
        }
    } else if let Some(t) = read(dir, "package.json") {
        r.files.push("package.json".into());
        let j: serde_json::Value = serde_json::from_str(&t).unwrap_or_default();
        let s = |v: &serde_json::Value| v.as_str().map(str::to_string);
        let raw_name = s(&j["name"]).unwrap_or_default();
        let name = raw_name.rsplit('/').next().unwrap_or("").to_string();
        r.name = Some(name.clone()).filter(|n| !n.is_empty());
        r.version = s(&j["version"]);
        let electron = ["dependencies", "devDependencies"].iter().any(|k| j[k].get("electron").is_some());
        if electron {
            r.kind = "electron".into();
            let build = &j["build"];
            let exe = s(&build["linux"]["executableName"]).or_else(|| s(&build["executableName"])).unwrap_or_else(|| name.clone());
            let out = s(&build["directories"]["output"]).unwrap_or_else(|| "dist".into());
            let title = s(&j["productName"]).or_else(|| s(&build["productName"])).unwrap_or_else(|| name.clone());
            r.build = "npm install --no-audit --no-fund && npx --yes electron-builder --linux dir".into();
            let n = crate::capture::package_name(&name);
            let icon = ["build/icon.png", "build/icons/512x512.png", "icon.png", "assets/icon.png"].iter().find(|p| has(dir, p)).map(|p| format!(" && install -Dm644 {p} /usr/share/icons/hicolor/512x512/apps/{n}.png")).unwrap_or_default();
            r.install = format!(
                "mkdir -p /opt/{n} /usr/bin /usr/share/applications && cp -a {out}/linux-unpacked/. /opt/{n}/ && ln -sf /opt/{n}/{exe} /usr/bin/{n} && printf '[Desktop Entry]\\nType=Application\\nName=%s\\nExec=/usr/bin/{n} %%U\\nIcon={n}\\nTerminal=false\\nCategories=Utility;\\n' {} > /usr/share/applications/{n}.desktop{icon}",
                crate::shell::sh_quote(&title)
            );
            r.tools = tools(&["npm", "node"]);
        } else if !j["bin"].is_null() {
            r.kind = "node".into();
            let bins: Vec<(String, String)> = match &j["bin"] {
                serde_json::Value::String(p) => vec![(name.clone(), p.clone())],
                serde_json::Value::Object(m) => m.iter().filter_map(|(k, v)| v.as_str().map(|p| (k.clone(), p.to_string()))).collect(),
                _ => vec![],
            };
            // Installé « globalement » dans un dossier du projet (.tamga/prefix), comme le ferait
            // « npm install -g » : dépendances de production à leur place, sans lancer les scripts de
            // développement du projet (« prepare »). L'installation capturée n'a plus qu'à copier.
            let dirname = if raw_name.is_empty() { name.clone() } else { raw_name.clone() };
            r.build = "npm install --no-audit --no-fund && npm run build --if-present && rm -rf .tamga && mkdir -p .tamga && npm pack --pack-destination .tamga && npm install -g --prefix \"$PWD/.tamga/prefix\" --omit=dev --no-audit --no-fund ./.tamga/*.tgz".into();
            let links: Vec<String> = bins
                .iter()
                .map(|(b, p)| {
                    let p = p.trim_start_matches("./");
                    format!("chmod 755 /usr/lib/node_modules/{dirname}/{p} && ln -sf ../lib/node_modules/{dirname}/{p} /usr/bin/{b}")
                })
                .collect();
            let parent = Path::new(&dirname).parent().map(|p| format!("/{}", p.display())).filter(|p| p != "/").unwrap_or_default();
            r.install = format!("mkdir -p /usr/lib/node_modules{parent} /usr/bin && cp -a .tamga/prefix/lib/node_modules/{dirname} /usr/lib/node_modules{parent}/ && {}", links.join(" && "));
            r.tools = tools(&["npm", "node"]);
        }
    } else if has(dir, "pyproject.toml") || has(dir, "setup.py") {
        r.kind = "python".into();
        if let Some(t) = read(dir, "pyproject.toml") {
            r.files.push("pyproject.toml".into());
            r.name = toml_value(&t, "project", "name").or_else(|| toml_value(&t, "tool.poetry", "name"));
            r.version = toml_value(&t, "project", "version").or_else(|| toml_value(&t, "tool.poetry", "version"));
            r.python_requires = pyproject_deps(&t);
        }
        if let Some(t) = read(dir, "setup.py") {
            r.files.push("setup.py".into());
            let (n, v) = setup_py(&t);
            r.name = r.name.take().or(n);
            r.version = r.version.take().or(v);
        }
        r.install = "PIP_BREAK_SYSTEM_PACKAGES=1 PIP_ROOT_USER_ACTION=ignore python3 -m pip install --no-deps --prefix=/usr .".into();
        r.tools = tools(&["python3"]);
    } else if let Some(pro) = std::fs::read_dir(dir).ok().and_then(|rd| {
        let mut v: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".pro")).collect();
        v.sort();
        v.into_iter().next()
    }) {
        r.kind = "qmake".into();
        let t = read(dir, &pro).unwrap_or_default();
        r.files.push(pro.clone());
        let val = |k: &str| t.lines().find_map(|l| l.trim().strip_prefix(k).map(|x| x.trim_start().trim_start_matches(['=', '+']).trim().to_string())).filter(|s| !s.is_empty() && !s.contains('$'));
        r.name = val("TARGET").or_else(|| Some(pro.trim_end_matches(".pro").to_string()));
        r.version = val("VERSION");
        r.build = "if command -v qmake6 >/dev/null 2>&1; then qmake6 PREFIX=/usr; elif command -v qmake-qt5 >/dev/null 2>&1; then qmake-qt5 PREFIX=/usr; else qmake PREFIX=/usr; fi && make".into();
        r.install = "make install".into();
        r.tools = tools(&["qmake6|qmake-qt5|qmake", "make", "c++"]);
    } else if has(dir, "SConstruct") {
        r.kind = "scons".into();
        r.files.push("SConstruct".into());
        r.build = "scons".into();
        r.install = "scons install".into();
        r.tools = tools(&["scons"]);
    } else if has(dir, "build.gradle") || has(dir, "build.gradle.kts") || has(dir, "settings.gradle") || has(dir, "settings.gradle.kts") {
        r.kind = "gradle".into();
        let settings = read(dir, "settings.gradle").or_else(|| read(dir, "settings.gradle.kts")).unwrap_or_default();
        r.name = settings.lines().find_map(|l| l.trim().strip_prefix("rootProject.name").map(|x| unquote(x.trim_start().trim_start_matches('=')))).filter(|s| !s.is_empty());
        let g = if has(dir, "gradlew") { "sh ./gradlew" } else { "gradle" };
        r.build = format!("{g} --no-daemon -x test build");
        r.artifact = Some("build/libs/*.jar".into());
        r.tools = if has(dir, "gradlew") { tools(&["java"]) } else { tools(&["gradle", "java"]) };
    } else if let Some(t) = read(dir, "pom.xml") {
        r.kind = "maven".into();
        r.files.push("pom.xml".into());
        // Le premier artifactId et la première version qui ne sont pas ceux du « parent ».
        let body = t.split("</parent>").last().unwrap_or(&t);
        let tag = |n: &str| body.find(&format!("<{n}>")).and_then(|i| body[i + n.len() + 2..].split('<').next()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && !s.contains('$'));
        r.name = tag("artifactId");
        r.version = tag("version");
        r.build = "mvn -B -DskipTests package".into();
        r.artifact = Some("target/*.jar".into());
        r.tools = tools(&["mvn", "java"]);
    } else if has(dir, "Makefile") || has(dir, "makefile") || has(dir, "GNUmakefile") {
        let mk = read(dir, "Makefile").or_else(|| read(dir, "makefile")).or_else(|| read(dir, "GNUmakefile")).unwrap_or_default();
        if mk.lines().any(|l| l.starts_with("install:") || l.starts_with("install :")) {
            r.kind = "make".into();
            r.build = "make".into();
            r.install = "make install PREFIX=/usr prefix=/usr".into();
            r.tools = tools(&["make", "cc"]);
        }
    }
    // Version : celle du dernier tag git, si le projet n'en dit rien (« v0.56.3 » → « 0.56.3 »).
    if r.version.is_none() && dir.join(".git").exists() {
        if let Some((Some(0), out, _)) = crate::distro::run_full("git", &["-C", &dir.to_string_lossy(), "describe", "--tags", "--abbrev=0"], 10) {
            let v = out.trim().trim_start_matches(['v', 'V']).to_string();
            if v.chars().next().is_some_and(|c| c.is_ascii_digit()) && !v.contains(char::is_whitespace) {
                r.version = Some(v);
            }
        }
    }
    if let Some(t) = read(dir, "requirements.txt") {
        r.files.push("requirements.txt".into());
        for n in python_names(t.lines()) {
            if !r.python_requires.contains(&n) {
                r.python_requires.push(n);
            }
        }
    }
    // Projet que TAMGA ne reconnaît pas : les commandes de la documentation.
    if r.kind.is_empty() {
        let cmds: Vec<String> = r.hints.iter().map(|h| h.command.clone()).collect();
        if let Some((b, i)) = commands_from_docs(&cmds) {
            r.kind = "docs".into();
            r.build = b;
            r.install = i;
        } else if let Some(s) = ["install.sh", "setup.sh", "install", "INSTALL.sh"].iter().find(|s| dir.join(s).is_file()) {
            r.kind = "script".into();
            r.install = format!("sh ./{s}");
        } else {
            r.kind = "unknown".into();
        }
    }
    r.missing = r.tools.iter().filter(|t| !t.split('|').any(|x| which(x).is_some())).cloned().collect();
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for (f, c) in files {
            let p = d.path().join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, c).unwrap();
        }
        d
    }

    #[test]
    fn cmake_meson_autotools() {
        let d = project(&[("CMakeLists.txt", "cmake_minimum_required(VERSION 3.16)\nproject(Hexa VERSION 2.4.1 LANGUAGES C)\n")]);
        let r = detect(d.path());
        assert_eq!((r.kind.as_str(), r.name.as_deref(), r.version.as_deref()), ("cmake", Some("Hexa"), Some("2.4.1")));
        assert_eq!(r.install, "cmake --install build");
        let d = project(&[("meson.build", "project('gnome-thing', 'c',\n  version : '45.1',\n  license: 'GPL')\n")]);
        let r = detect(d.path());
        assert_eq!((r.kind.as_str(), r.name.as_deref(), r.version.as_deref()), ("meson", Some("gnome-thing"), Some("45.1")));
        let d = project(&[("configure.ac", "AC_INIT([htop],[3.3.0],[htop@groups.io])\nLT_INIT\n"), ("autogen.sh", "#!/bin/sh\nautoreconf -fi\n")]);
        let r = detect(d.path());
        assert_eq!((r.kind.as_str(), r.name.as_deref(), r.version.as_deref()), ("autotools", Some("htop"), Some("3.3.0")));
        assert!(r.build.starts_with("NOCONFIGURE=1 sh ./autogen.sh && sh ./configure --prefix=/usr"), "{}", r.build);
        let d = project(&[("configure", "#!/bin/sh\nPACKAGE_TARNAME='jq'\nPACKAGE_VERSION='1.7.1'\n")]);
        let r = detect(d.path());
        assert_eq!((r.kind.as_str(), r.name.as_deref(), r.version.as_deref()), ("autotools", Some("jq"), Some("1.7.1")));
    }

    #[test]
    fn rust_go_python() {
        let d = project(&[("Cargo.toml", "[package]\nname = \"hexyl\"\nversion = \"0.16.0\" # comment\nedition = \"2021\"\n\n[dependencies]\nclap = \"4\"\n"), ("src/main.rs", "fn main(){}"), ("Cargo.lock", ""), ("src/bin/hexyl-extra.rs", "")]);
        let r = detect(d.path());
        assert_eq!((r.kind.as_str(), r.name.as_deref(), r.version.as_deref()), ("rust", Some("hexyl"), Some("0.16.0")));
        assert_eq!(r.build, "cargo build --release --locked");
        assert_eq!(r.install, "install -Dm755 target/release/hexyl /usr/bin/hexyl && install -Dm755 target/release/hexyl-extra /usr/bin/hexyl-extra");
        let d = project(&[("Cargo.toml", "[package]\nname = \"x\"\nversion = \"1.0.0\"\n[[bin]]\nname = \"outil\"\npath = \"src/o.rs\"\n")]);
        assert_eq!(detect(d.path()).install, "install -Dm755 target/release/outil /usr/bin/outil");
        // Bibliothèque seule : rien à installer.
        let d = project(&[("Cargo.toml", "[package]\nname = \"lib\"\nversion = \"1.0.0\"\n"), ("src/lib.rs", "")]);
        assert_eq!(detect(d.path()).kind, "unknown");
        let d = project(&[("go.mod", "module github.com/junegunn/fzf/v2\n\ngo 1.21\n"), ("main.go", "package main\nfunc main(){}\n")]);
        let r = detect(d.path());
        assert_eq!((r.kind.as_str(), r.name.as_deref()), ("go", Some("fzf")));
        assert_eq!(r.build, "mkdir -p .tamga/bin && go build -trimpath -o .tamga/bin/fzf .");
        let d = project(&[("go.mod", "module example.org/outils\n"), ("cmd/a/main.go", "package main"), ("lib.go", "package outils")]);
        assert!(detect(d.path()).build.ends_with("./cmd/..."));
        let d = project(&[("pyproject.toml", "[project]\nname = \"yt-thing\"\nversion = \"2.1\"\ndependencies = [\n  \"requests>=2.31\",\n  \"rich\", # couleurs\n]\n"), ("requirements.txt", "requests\nPillow[jpeg]==10.0 ; python_version<'3.13'\n-r other.txt\n")]);
        let r = detect(d.path());
        assert_eq!((r.kind.as_str(), r.name.as_deref(), r.version.as_deref()), ("python", Some("yt-thing"), Some("2.1")));
        assert_eq!(r.python_requires, vec!["requests", "rich", "Pillow"]);
        assert!(r.install.starts_with("PIP_BREAK_SYSTEM_PACKAGES=1 "));
    }

    #[test]
    fn node_and_electron() {
        let d = project(&[("package.json", r#"{"name": "@scope/joke-cli", "version": "3.0.1", "bin": {"joke": "./bin/joke.js", "jk": "bin/jk.js"}}"#)]);
        let r = detect(d.path());
        assert_eq!((r.kind.as_str(), r.name.as_deref(), r.version.as_deref()), ("node", Some("joke-cli"), Some("3.0.1")));
        assert!(r.install.contains("cp -a .tamga/prefix/lib/node_modules/@scope/joke-cli /usr/lib/node_modules/@scope/"), "{}", r.install);
        assert!(r.install.contains("ln -sf ../lib/node_modules/@scope/joke-cli/bin/joke.js /usr/bin/joke"), "{}", r.install);
        assert!(r.install.contains("/usr/bin/jk"));
        let d = project(&[("package.json", r#"{"name": "notes", "productName": "Mes Notes", "version": "1.2.0", "devDependencies": {"electron": "^30"}, "build": {"linux": {"executableName": "mes-notes"}}}"#), ("build/icon.png", "png")]);
        let r = detect(d.path());
        assert_eq!(r.kind, "electron");
        assert!(r.install.contains("cp -a dist/linux-unpacked/. /opt/notes/ && ln -sf /opt/notes/mes-notes /usr/bin/notes"), "{}", r.install);
        assert!(r.install.contains("Name=%s") && r.install.contains("'Mes Notes'") && r.install.contains("install -Dm644 build/icon.png /usr/share/icons/hicolor/512x512/apps/notes.png"));
        // Une application web ou une bibliothèque : rien à installer.
        let d = project(&[("package.json", r#"{"name": "site", "scripts": {"start": "vite"}}"#)]);
        assert_eq!(detect(d.path()).kind, "unknown");
    }

    #[test]
    fn qmake_scons_java() {
        let d = project(&[("editeur.pro", "QT += widgets\nTARGET = editeur\nVERSION = 0.9\n")]);
        let r = detect(d.path());
        assert_eq!((r.kind.as_str(), r.name.as_deref(), r.version.as_deref()), ("qmake", Some("editeur"), Some("0.9")));
        assert!(r.tools.contains(&"qmake6|qmake-qt5|qmake".to_string()));
        assert_eq!(detect(project(&[("SConstruct", "")]).path()).kind, "scons");
        let d = project(&[("settings.gradle", "rootProject.name = 'jeu'\n"), ("build.gradle", "plugins { id 'application' }\n"), ("gradlew", "")]);
        let r = detect(d.path());
        assert_eq!((r.kind.as_str(), r.name.as_deref(), r.artifact.as_deref()), ("gradle", Some("jeu"), Some("build/libs/*.jar")));
        assert_eq!(r.install, "");
        let d = project(&[("pom.xml", "<project><parent><artifactId>p</artifactId><version>9</version></parent><artifactId>outil</artifactId><version>1.4</version></project>")]);
        let r = detect(d.path());
        assert_eq!((r.kind.as_str(), r.name.as_deref(), r.version.as_deref()), ("maven", Some("outil"), Some("1.4")));
    }

    #[test]
    fn docs_commands() {
        let readme = "# Outil\n\nBuild it:\n\n```sh\ngit clone https://example.org/outil\ncd outil\nsudo apt install libgtk-3-dev libsdl2-dev\nmkdir build\ncd build\ncmake ..\nmake -j4\nsudo make install\n```\n\nOr on Fedora: `sudo dnf install gtk3-devel`\n\n    $ sudo dnf install SDL2-devel\n";
        let (b, s) = doc_commands(readme);
        assert_eq!(s, vec!["apt install libgtk-3-dev libsdl2-dev", "dnf install SDL2-devel"]);
        assert!(b.contains(&"cmake ..".to_string()));
        let (build, install) = commands_from_docs(&b).unwrap();
        assert_eq!(build, "mkdir -p build && cd build && cmake .. && make -j4");
        assert_eq!(install, "cd build && make install");
        let (build, install) = commands_from_docs(&["./build.sh && sudo ./install.sh --prefix=/usr".to_string()]).unwrap();
        assert_eq!((build.as_str(), install.as_str()), ("./build.sh", "./install.sh --prefix=/usr"));
        // Le projet n'a ni CMakeLists ni Makefile : la recette vient du README.
        let d = project(&[("README.md", readme)]);
        let r = detect(d.path());
        assert_eq!(r.kind, "docs");
        assert_eq!(r.install, "cd build && make install");
        assert_eq!(r.system_hints.len(), 2);
        assert!(commands_from_docs(&["make".to_string()]).is_none(), "sans commande d'installation, rien");
    }

    #[test]
    fn packaging_files_and_missing_tools() {
        let d = project(&[("CMakeLists.txt", "project(x)"), ("debian/control", "Source: x\n"), ("x.spec", "Name: x\n"), ("PKGBUILD", "pkgname=x\n")]);
        let r = detect(d.path());
        for f in ["debian/control", "PKGBUILD", "x.spec", "CMakeLists.txt"] {
            assert!(r.files.contains(&f.to_string()), "{f} : {:?}", r.files);
        }
        let d = project(&[("SConstruct", "")]);
        let r = detect(d.path());
        assert_eq!(r.missing.is_empty(), which("scons").is_some());
    }
}
