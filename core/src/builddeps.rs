//! Outils et bibliothèques qu'il faut pour fabriquer un code source, et leur installation.
//!
//! TAMGA les cherche avant de fabriquer :
//!  - dans les fichiers d'empaquetage du projet, quand il y en a pour ce système (debian/control sur
//!    Debian, Ubuntu, Mint… ; fichier .spec sur Fedora et openSUSE ; PKGBUILD sur Arch) ;
//!  - dans ce que demandent ses fichiers de fabrication : modules pkg-config (`pkg_check_modules`,
//!    `dependency()` de Meson, `PKG_CHECK_MODULES`), paquets CMake (`find_package`) ;
//!  - dans sa documentation (lignes « apt install … », « dnf install … » pour ce système) ;
//!  - et les outils eux-mêmes (cmake, meson, cargo, go, npm…).
//! Puis, si la fabrication échoue, dans ce qu'elle a affiché (« No package 'gtk+-3.0' found »,
//! « Could not find a package configuration file provided by "Qt6" », « fatal error: SDL.h: No such
//! file or directory », « cmake: command not found »…), et TAMGA recommence.
//!
//! Chaque besoin est traduit en paquet du système : dnf et zypper savent installer
//! « pkgconfig(gtk+-3.0) », « cmake(Qt6) » ou « /usr/bin/cmake » ; pacman et apt cherchent le fichier
//! (.pc, en-tête, programme) dans la liste des fichiers des paquets (pacman -F, apt-file).
//!
//! Build tools and libraries a source tree needs, found in its packaging, build and documentation
//! files and in build errors, then installed with the system's package manager.

use crate::distro::which;
use crate::recipe::Recipe;
use crate::shell::sh_quote as sq;
use crate::sysrepo::Manager;
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Un besoin.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(tag = "type", content = "name", rename_all = "snake_case")]
pub enum Need {
    /// Programme (« cmake » ; « qmake6|qmake-qt5|qmake » : l'un d'eux).
    Tool(String),
    /// Module pkg-config (« gtk+-3.0 »).
    PkgConfig(String),
    /// Paquet CMake (« Qt6 », « SDL2 »).
    #[serde(rename = "cmake")]
    CMake(String),
    /// En-tête C (« SDL2/SDL.h »).
    Header(String),
    /// Paquet de ce système, nommé par le projet ou sa documentation.
    Package(String),
    /// Bibliothèque demandée à l'édition des liens (« -lImlib2 » : « Imlib2 »).
    Library(String),
}

impl Need {
    /// Texte court pour l'afficher.
    pub fn label(&self) -> String {
        match self {
            Need::Tool(t) => t.split('|').next().unwrap_or(t).to_string(),
            Need::PkgConfig(p) => p.clone(),
            Need::CMake(c) => format!("{c} (CMake)"),
            Need::Header(h) => h.clone(),
            Need::Package(p) => p.clone(),
            Need::Library(l) => format!("lib{l}"),
        }
    }
}

/// Un besoin et ce qui le dit.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Wanted {
    pub need: Need,
    /// Fichier (« CMakeLists.txt », « debian/control », « README.md ») ou « fabrication ».
    pub from: String,
}

fn push(out: &mut Vec<Wanted>, need: Need, from: &str) {
    if !out.iter().any(|w| w.need == need) {
        out.push(Wanted { need, from: from.to_string() });
    }
}

fn read(dir: &Path, f: &str) -> Option<String> {
    let p = dir.join(f);
    let m = std::fs::metadata(&p).ok()?;
    if !m.is_file() || m.len() > 2 * 1024 * 1024 {
        return None;
    }
    std::fs::read(&p).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Modules nommés dans une liste « gtk+-3.0 >= 3.22 glib-2.0 » (les versions sont laissées).
fn module_names(list: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip_next = false;
    for tok in list.split(|c: char| c.is_whitespace() || c == ',') {
        let t = tok.trim().trim_matches(|c| c == '[' || c == ']' || c == '"' || c == '\'' || c == '(' || c == ')');
        if t.is_empty() {
            continue;
        }
        if skip_next {
            skip_next = false;
            continue;
        }
        if matches!(t, ">=" | "<=" | "=" | ">" | "<" | "==" | "!=") {
            skip_next = true;
            continue;
        }
        if t.starts_with('$') || t.chars().next().is_some_and(|c| c.is_ascii_digit()) || t.contains("${") {
            continue;
        }
        let t = t.split(['>', '<', '=']).next().unwrap_or(t);
        if !t.is_empty() && !out.contains(&t.to_string()) {
            out.push(t.to_string());
        }
    }
    out
}

/// Contenu des appels « fonction( … ) » d'un texte (insensible à la casse pour le nom).
fn calls<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let low = text.to_lowercase();
    let needle = format!("{}(", name.to_lowercase());
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = low[from..].find(&needle) {
        let start = from + i + needle.len();
        // Le nom ne doit pas être la fin d'un autre (« my_find_package( »).
        let before = low[..from + i].chars().last();
        let mut depth = 1;
        let mut end = start;
        for (k, c) in text[start..].char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = start + k;
                        break;
                    }
                }
                _ => {}
            }
        }
        if before.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '_') && end > start {
            out.push(&text[start..end]);
        }
        from = start;
    }
    out
}

/// Modules de CMake (« FindZLIB.cmake ») : le module pkg-config qui va avec. `None` : rien à installer
/// (Threads, PkgConfig…) ; absent de la liste : paquet CMake « cmake(Nom) ».
fn cmake_module(name: &str) -> Option<Option<Need>> {
    let pc = |m: &str| Some(Some(Need::PkgConfig(m.to_string())));
    match name {
        "Threads" | "PkgConfig" | "Python" | "Python3" | "Python2" | "PythonInterp" | "Git" | "Doxygen" | "Gettext" | "Intl" | "Iconv" | "Perl" | "UnixCommands" => Some(None),
        "ZLIB" => pc("zlib"),
        "PNG" => pc("libpng"),
        "JPEG" => pc("libjpeg"),
        "TIFF" => pc("libtiff-4"),
        "OpenSSL" => pc("openssl"),
        "CURL" => pc("libcurl"),
        "X11" => pc("x11"),
        "OpenGL" => pc("gl"),
        "Freetype" => pc("freetype2"),
        "Fontconfig" => pc("fontconfig"),
        "LibXml2" => pc("libxml-2.0"),
        "EXPAT" => pc("expat"),
        "BZip2" => pc("bzip2"),
        "LibLZMA" => pc("liblzma"),
        "SQLite3" => pc("sqlite3"),
        "Curses" | "CURSES" => pc("ncurses"),
        "GLEW" => pc("glew"),
        "GTK3" | "GTK" => pc("gtk+-3.0"),
        "ALSA" => pc("alsa"),
        "PostgreSQL" => pc("libpq"),
        "Boost" => Some(Some(Need::Header("boost/version.hpp".into()))),
        "Vulkan" => pc("vulkan"),
        "Wayland" => pc("wayland-client"),
        _ => None,
    }
}

/// Besoins lus dans les fichiers du projet, pour ce gestionnaire de paquets. Les outils viennent de la
/// recette (ceux qui manquent).
pub fn from_project(dir: &Path, r: &Recipe, m: Manager) -> Vec<Wanted> {
    let mut out = Vec::new();
    for t in &r.missing {
        push(&mut out, Need::Tool(t.clone()), "recette");
    }
    // Fichiers d'empaquetage faits pour ce système : la liste exacte de l'éditeur.
    match m {
        Manager::Apt => {
            if let Some(c) = read(dir, "debian/control") {
                for p in debian_build_depends(&c) {
                    push(&mut out, Need::Package(p), "debian/control");
                }
            }
        }
        Manager::Dnf | Manager::Zypper => {
            for f in r.files.iter().filter(|f| f.ends_with(".spec")) {
                if let Some(c) = read(dir, f) {
                    for p in spec_build_requires(&c) {
                        push(&mut out, Need::Package(p), f);
                    }
                }
            }
        }
        Manager::Pacman => {
            if let Some(c) = read(dir, "PKGBUILD") {
                for p in pkgbuild_array(&c, "makedepends").into_iter().chain(pkgbuild_array(&c, "depends")) {
                    push(&mut out, Need::Package(p), "PKGBUILD");
                }
            }
        }
    }
    // Ce que demandent les fichiers de fabrication.
    if let Some(t) = read(dir, "CMakeLists.txt") {
        cmake_needs(&t, "CMakeLists.txt", &mut out);
    }
    if let Ok(rd) = std::fs::read_dir(dir.join("cmake")) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.ends_with(".cmake") && !n.starts_with("Find") {
                if let Some(t) = read(dir, &format!("cmake/{n}")) {
                    cmake_needs(&t, &format!("cmake/{n}"), &mut out);
                }
            }
        }
    }
    for f in ["meson.build", "src/meson.build"] {
        if let Some(t) = read(dir, f) {
            for c in calls(&t, "dependency") {
                if let Some(first) = c.split(',').next() {
                    let name = first.trim().trim_matches(|c| c == '\'' || c == '"').to_string();
                    let optional = c.contains("required: false") || c.contains("required : false");
                    if !name.is_empty() && !optional && !matches!(name.as_str(), "threads" | "dl" | "m" | "rt" | "openmp" | "qt5" | "qt6" | "boost" | "python3" | "intl" | "iconv") && !name.contains(' ') {
                        push(&mut out, Need::PkgConfig(name), f);
                    }
                }
            }
        }
    }
    if let Some(t) = read(dir, "configure.ac").or_else(|| read(dir, "configure.in")) {
        for c in calls(&t, "PKG_CHECK_MODULES") {
            // PKG_CHECK_MODULES([VAR], [modules], [si trouvé], [sinon]) : sans « sinon », obligatoire.
            let args: Vec<&str> = split_m4_args(c);
            if args.len() >= 2 && args.len() < 4 {
                for m in module_names(args[1]) {
                    push(&mut out, Need::PkgConfig(m), "configure.ac");
                }
            }
        }
        if t.contains("AC_PROG_CXX") {
            push(&mut out, Need::Tool("c++".into()), "configure.ac");
        }
        if t.contains("PKG_CHECK_MODULES") || t.contains("PKG_PROG_PKG_CONFIG") {
            push(&mut out, Need::Tool("pkg-config".into()), "configure.ac");
        }
    }
    // La documentation, quand elle parle de ce système.
    for h in &r.system_hints {
        let words: Vec<&str> = h.command.split_whitespace().collect();
        let ours = match m {
            Manager::Apt => matches!(words.first(), Some(&"apt") | Some(&"apt-get")),
            Manager::Dnf => matches!(words.first(), Some(&"dnf") | Some(&"yum")),
            Manager::Zypper => words.first() == Some(&"zypper"),
            Manager::Pacman => words.first() == Some(&"pacman"),
        };
        if !ours {
            continue;
        }
        for w in words.iter().skip(2) {
            if w.starts_with('-') || w.contains('$') || w.contains('`') || *w == "install" || *w == "in" {
                continue;
            }
            push(&mut out, Need::Package(w.trim_matches(|c| c == '\'' || c == '"').to_string()), &h.file);
        }
    }
    out
}

/// Arguments d'un appel m4 (« [a], [b c], [d] »), crochets enlevés, en tenant compte des crochets imbriqués.
fn split_m4_args(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    for (i, c) in s.char_indices() {
        match c {
            '[' | '(' => depth += 1,
            ']' | ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(s[start..i].trim().trim_start_matches('[').trim_end_matches(']').trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    let last = s[start..].trim().trim_start_matches('[').trim_end_matches(']').trim();
    if !last.is_empty() {
        out.push(last);
    }
    out
}

fn cmake_needs(t: &str, from: &str, out: &mut Vec<Wanted>) {
    for c in calls(t, "find_package") {
        let toks: Vec<&str> = c.split_whitespace().collect();
        let Some(name) = toks.first().map(|s| s.trim_matches('"')) else { continue };
        if name.starts_with('$') || toks.contains(&"QUIET") && !toks.contains(&"REQUIRED") {
            continue;
        }
        // Qt : chaque composant est un paquet CMake (« Qt6Widgets »).
        if name == "Qt6" || name == "Qt5" {
            let comps: Vec<&&str> = toks.iter().skip_while(|t| **t != "COMPONENTS" && **t != "REQUIRED").skip(1).filter(|t| t.chars().next().is_some_and(|c| c.is_ascii_uppercase())).collect();
            if comps.is_empty() {
                push(out, Need::CMake(name.to_string()), from);
            }
            for comp in comps {
                if **comp != *"COMPONENTS" && **comp != *"REQUIRED" {
                    push(out, Need::CMake(format!("{name}{comp}")), from);
                }
            }
            continue;
        }
        match cmake_module(name) {
            Some(Some(n)) => push(out, n, from),
            Some(None) => {}
            None => push(out, Need::CMake(name.to_string()), from),
        }
    }
    for f in ["pkg_check_modules", "pkg_search_module"] {
        for c in calls(t, f) {
            let toks: Vec<&str> = c.split_whitespace().collect();
            let optional = !toks.contains(&"REQUIRED");
            if optional && f == "pkg_search_module" {
                continue;
            }
            let rest: Vec<&str> = toks.iter().skip(1).copied().filter(|t| !matches!(*t, "REQUIRED" | "QUIET" | "IMPORTED_TARGET" | "GLOBAL" | "NO_CMAKE_PATH" | "NO_CMAKE_ENVIRONMENT_PATH")).collect();
            if optional {
                continue;
            }
            for m in module_names(&rest.join(" ")) {
                push(out, Need::PkgConfig(m), from);
            }
        }
    }
    if t.contains("find_package(PkgConfig") || t.contains("pkg_check_modules") {
        push(out, Need::Tool("pkg-config".into()), from);
    }
}

/// « Build-Depends: debhelper-compat (= 13), libgtk-3-dev (>= 3.22), cmake | cmake3, pkgconf <!nocheck> »
/// → [libgtk-3-dev, cmake, pkgconf] (les outils de debhelper ne servent pas ici).
pub fn debian_build_depends(control: &str) -> Vec<String> {
    let fields = crate::deb::parse_control(control);
    let mut out = Vec::new();
    for (k, v) in fields {
        if !matches!(k.as_str(), "Build-Depends" | "Build-Depends-Arch" | "Build-Depends-Indep") {
            continue;
        }
        for item in v.split(',') {
            let first = item.split('|').next().unwrap_or("").trim();
            let name: String = first.chars().take_while(|c| !c.is_whitespace() && *c != '(' && *c != '[' && *c != '<' && *c != ':').collect();
            if name.is_empty() || name.starts_with("debhelper") || name.starts_with("dh-") || name.starts_with('$') {
                continue;
            }
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// « BuildRequires: gcc-c++, pkgconfig(gtk+-3.0) >= 3.22 cmake » → [gcc-c++, pkgconfig(gtk+-3.0), cmake].
pub fn spec_build_requires(spec: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in spec.lines() {
        let Some(rest) = line.trim().strip_prefix("BuildRequires:") else { continue };
        let mut skip_next = false;
        // Dépendances « riches » de rpm (« (a or b) ») : laissées.
        let mut depth = 0i32;
        for tok in rest.split(|c: char| c.is_whitespace() || c == ',') {
            let t = tok.trim();
            if t.is_empty() {
                continue;
            }
            if depth > 0 || t.starts_with('(') {
                depth += t.matches('(').count() as i32 - t.matches(')').count() as i32;
                continue;
            }
            if skip_next {
                skip_next = false;
                continue;
            }
            if matches!(t, ">=" | "<=" | "=" | ">" | "<") {
                skip_next = true;
                continue;
            }
            if t.contains('%') {
                continue;
            }
            if !out.contains(&t.to_string()) {
                out.push(t.to_string());
            }
        }
    }
    out
}

/// Valeurs d'un tableau d'un PKGBUILD (« makedepends=('cmake' 'qt6-base>=6.5') »).
pub fn pkgbuild_array(pkgbuild: &str, name: &str) -> Vec<String> {
    let Some(i) = pkgbuild.find(&format!("\n{name}=(")).map(|i| i + 1).or_else(|| pkgbuild.starts_with(&format!("{name}=(")).then_some(0)) else { return vec![] };
    let rest = &pkgbuild[i + name.len() + 2..];
    let inner = rest.split(')').next().unwrap_or("");
    // Commentaires « # … » jusqu'à la fin de la ligne.
    let inner: String = inner.lines().map(|l| l.split(" #").next().unwrap_or(l)).collect::<Vec<_>>().join(" ");
    inner
        .split_whitespace()
        .map(|t| t.trim_matches(|c| c == '\'' || c == '"'))
        .filter(|t| !t.is_empty() && !t.starts_with('#') && !t.contains('$'))
        .map(|t| t.split(['>', '<', '=']).next().unwrap_or(t).to_string())
        .collect()
}

/// Besoins lus dans ce qu'a affiché une fabrication qui a échoué.
pub fn from_log(log: &str) -> Vec<Wanted> {
    let mut out = Vec::new();
    let from = "fabrication";
    let between = |l: &str, a: &str, b: &str| -> Option<String> {
        let i = l.find(a)? + a.len();
        let j = l[i..].find(b)?;
        Some(l[i..i + j].trim().to_string()).filter(|s| !s.is_empty() && s.len() < 120)
    };
    for line in log.lines() {
        let l = line.trim();
        if let Some(m) = between(l, "No package '", "' found").or_else(|| between(l, "Package '", "', required by")) {
            push(&mut out, Need::PkgConfig(m), from);
        } else if let Some(m) = between(l, "Package ", " was not found in the pkg-config search path") {
            push(&mut out, Need::PkgConfig(m), from);
        } else if l.contains("not found, tried pkgconfig") || l.starts_with("Run-time dependency") && l.contains(" found: NO") || l.contains("Dependency \"") && l.contains("\" not found") {
            // Meson : « Run-time dependency gtk4 found: NO (tried pkgconfig) », « Dependency "gtk4" not found ».
            let name = between(l, "Run-time dependency ", " found").or_else(|| between(l, "Dependency \"", "\" not found"));
            if let Some(n) = name {
                let n = n.split_whitespace().next().unwrap_or(&n).to_string();
                push(&mut out, Need::PkgConfig(n), from);
            }
        } else if let Some(m) = between(l, "The system library `", "` required by crate") {
            push(&mut out, Need::PkgConfig(m), from);
        } else if let Some(m) = between(l, "Could not find a package configuration file provided by \"", "\"") {
            push(&mut out, Need::CMake(m), from);
        } else if let Some(m) = between(l, "Could NOT find ", " ") {
            let name = m.trim_end_matches(':').to_string();
            match cmake_module(&name) {
                Some(Some(n)) => push(&mut out, n, from),
                Some(None) => {}
                None => push(&mut out, Need::CMake(name), from),
            }
        } else if let Some(h) = between(l, "fatal error: ", ": No such file or directory").or_else(|| between(l, "fatal error: '", "' file not found")) {
            if h.ends_with(".h") || h.ends_with(".hpp") || h.ends_with(".hh") || !h.contains('.') {
                push(&mut out, Need::Header(h.trim_matches('\'').to_string()), from);
            }
        } else if l.contains("No CMAKE_CXX_COMPILER could be found") {
            push(&mut out, Need::Tool("c++".into()), from);
        } else if l.contains("No CMAKE_C_COMPILER could be found") || l.contains("no acceptable C compiler found") {
            push(&mut out, Need::Tool("cc".into()), from);
        } else if l.contains("Could not find directory of OpenSSL installation") {
            push(&mut out, Need::PkgConfig("openssl".into()), from);
        } else if let Some(t) = between(l, "sh: 1: ", ": not found").or_else(|| between(l, ": ", ": command not found")).or_else(|| between(l, "env: '", "': No such file or directory")) {
            let t = t.rsplit(": ").next().unwrap_or(&t).to_string();
            if !t.contains(' ') && !t.contains('/') && t.len() < 40 {
                push(&mut out, Need::Tool(t), from);
            }
        } else if (l.starts_with("make: ") || l.starts_with("make[")) && (l.ends_with(": No such file or directory") || l.ends_with(": Command not found")) {
            // « make: cc: No such file or directory » : le programme lancé par make manque.
            let parts: Vec<&str> = l.split(": ").collect();
            if parts.len() >= 3 {
                let t = parts[parts.len() - 2].trim();
                if !t.contains(' ') && !t.contains('/') && t.len() < 40 && !t.ends_with(".h") {
                    push(&mut out, Need::Tool(t.to_string()), from);
                }
            }
        } else if let Some(lib) = l.split("cannot find -l").nth(1).filter(|_| l.contains("ld")) {
            // « /usr/bin/ld: cannot find -lImlib2: No such file or directory » : la bibliothèque manque.
            let lib: String = lib.chars().take_while(|c| c.is_ascii_alphanumeric() || "_+-.".contains(*c)).collect();
            let lib = lib.trim_end_matches(['.', ':']).to_string();
            if !lib.is_empty() && lib.len() < 60 {
                push(&mut out, Need::Library(lib), from);
            }
        } else if l.contains("gyp ERR! find Python") {
            push(&mut out, Need::Tool("python3".into()), from);
        }
    }
    out
}

/* ------------------------------------------------------------------ ce qui est déjà là */

/// Le besoin est-il déjà satisfait sur cet ordinateur ?
pub fn satisfied(n: &Need, m: Manager) -> bool {
    match n {
        Need::Tool(t) => t.split('|').any(|x| which(&tool_command(x)).is_some()),
        Need::PkgConfig(p) => ["pkg-config", "pkgconf"].iter().any(|c| crate::distro::run_full(c, &["--exists", p], 10).is_some_and(|(code, _, _)| code == Some(0))),
        Need::CMake(c) => cmake_found(c),
        Need::Header(h) => include_dirs().iter().any(|d| Path::new(d).join(h).exists()),
        Need::Package(p) => installed(p, m),
        Need::Library(l) => lib_dirs().iter().any(|d| Path::new(d).join(format!("lib{l}.so")).exists() || Path::new(d).join(format!("lib{l}.a")).exists()),
    }
}

fn lib_dirs() -> Vec<String> {
    let mut v: Vec<String> = ["/usr/lib64", "/usr/lib", "/lib64", "/lib", "/usr/local/lib64", "/usr/local/lib"].iter().map(|s| s.to_string()).collect();
    for base in ["/usr/lib", "/lib"] {
        if let Ok(rd) = std::fs::read_dir(base) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if n.ends_with("-linux-gnu") || n.ends_with("-linux-gnueabihf") {
                    v.push(format!("{base}/{n}"));
                }
            }
        }
    }
    v
}

/// Programme à chercher pour un outil (« cc » : n'importe quel compilateur C).
fn tool_command(t: &str) -> String {
    t.to_string()
}

fn include_dirs() -> Vec<String> {
    let mut v = vec!["/usr/include".to_string(), "/usr/local/include".to_string()];
    if let Ok(rd) = std::fs::read_dir("/usr/include") {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.ends_with("-linux-gnu") || n.ends_with("-linux-gnueabihf") {
                v.push(format!("/usr/include/{n}"));
            }
        }
    }
    v
}

fn cmake_found(name: &str) -> bool {
    let mut dirs = vec!["/usr/lib/cmake".to_string(), "/usr/lib64/cmake".to_string(), "/usr/share/cmake".to_string(), "/usr/local/lib/cmake".to_string()];
    if let Ok(rd) = std::fs::read_dir("/usr/lib") {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.ends_with("-linux-gnu") || n.ends_with("-linux-gnueabihf") {
                dirs.push(format!("/usr/lib/{n}/cmake"));
            }
        }
    }
    let low = name.to_lowercase();
    dirs.iter().any(|d| {
        let base = Path::new(d);
        [name.to_string(), low.clone()].iter().any(|n| {
            let dir = base.join(n);
            [format!("{name}Config.cmake"), format!("{low}-config.cmake"), format!("{name}-config.cmake"), format!("{low}Config.cmake")].iter().any(|f| dir.join(f).exists())
        })
    })
}

fn installed(p: &str, m: Manager) -> bool {
    let ok = |cmd: &str, args: &[&str]| crate::distro::run_full(cmd, args, 20).is_some_and(|(code, out, _)| code == Some(0) && !out.contains("deinstall"));
    match m {
        Manager::Apt => ok("dpkg-query", &["-W", "-f=${Status}\n", p]) && crate::distro::run_full("dpkg-query", &["-W", "-f=${Status}", p], 20).is_some_and(|(_, o, _)| o.contains("install ok installed")),
        Manager::Dnf | Manager::Zypper => ok("rpm", &["-q", "--whatprovides", p]),
        Manager::Pacman => ok("pacman", &["-T", p]),
    }
}

/* ------------------------------------------------------------------ traduction en paquets */

/// Paquet qui fournit un outil, par gestionnaire (apt, dnf/zypper, pacman).
fn tool_package(t: &str, m: Manager) -> Option<String> {
    let row: (&str, &str, &str) = match t {
        "cc" | "gcc" | "c99" | "c89" => ("gcc", "gcc", "gcc"),
        "c++" | "g++" => ("g++", "gcc-c++", "gcc"),
        "make" => ("make", "make", "make"),
        "cmake" => ("cmake", "cmake", "cmake"),
        "meson" => ("meson", "meson", "meson"),
        "ninja" => ("ninja-build", "/usr/bin/ninja", "ninja"),
        "pkg-config" | "pkgconf" => ("pkgconf", "/usr/bin/pkg-config", "pkgconf"),
        "autoreconf" | "autoconf" => ("autoconf", "autoconf", "autoconf"),
        "automake" | "aclocal" => ("automake", "automake", "automake"),
        "libtoolize" | "libtool" => ("libtool", "libtool", "libtool"),
        "cargo" | "rustc" => ("cargo", "cargo", "rust"),
        "go" => ("golang-go", "golang", "go"),
        "npm" | "npx" => ("npm", "npm", "npm"),
        "node" | "nodejs" => ("nodejs", "nodejs", "nodejs"),
        "python3" | "python" => ("python3", "python3", "python"),
        "pip" | "pip3" => ("python3-pip", "python3-pip", "python-pip"),
        "qmake6" => ("qmake6", "/usr/bin/qmake6", "qt6-base"),
        "qmake-qt5" | "qmake" => ("qtbase5-dev", "/usr/bin/qmake-qt5", "qt5-base"),
        "scons" => ("scons", "scons", "scons"),
        "mvn" => ("maven", "maven", "maven"),
        "gradle" => ("gradle", "gradle", "gradle"),
        "java" | "javac" => ("default-jdk", "java-devel", "jdk-openjdk"),
        "git" => ("git", "git", "git"),
        "flex" => ("flex", "flex", "flex"),
        "bison" | "yacc" => ("bison", "bison", "bison"),
        "msgfmt" | "gettext" => ("gettext", "gettext", "gettext"),
        "xsltproc" => ("xsltproc", "/usr/bin/xsltproc", "libxslt"),
        "gperf" => ("gperf", "gperf", "gperf"),
        "nasm" => ("nasm", "nasm", "nasm"),
        "perl" => ("perl", "perl", "perl"),
        "patch" => ("patch", "patch", "patch"),
        // Graveur : xorriso (images ISO, CD, DVD, Blu-ray) ; Arch le range dans libisoburn.
        "xorriso" => ("xorriso", "xorriso", "libisoburn"),
        "cdrskin" => ("cdrskin", "cdrskin", "libburn"),
        "cdrdao" => ("cdrdao", "cdrdao", "cdrdao"),
        "dvdauthor" => ("dvdauthor", "dvdauthor", "dvdauthor"),
        "vcdimager" => ("vcdimager", "vcdimager", "vcdimager"),
        // Pochette importée depuis un PDF.
        "pdftoppm" => ("poppler-utils", "poppler-utils", "poppler"),
        // Image UDF d'un DVD vidéo (Arch : mkisofs de cdrtools).
        "genisoimage" => ("genisoimage", "genisoimage", "cdrtools"),
        // CD audio : ffmpeg convertit la musique (Fedora : ffmpeg-free, qui fournit /usr/bin/ffmpeg).
        "ffmpeg" | "ffprobe" => ("ffmpeg", "/usr/bin/ffmpeg", "ffmpeg"),
        // Clé USB d'installation de Windows : FAT32, et install.wim découpé (Fedora : wimlib-utils).
        "mkfs.vfat" => ("dosfstools", "dosfstools", "dosfstools"),
        "sfdisk" => ("fdisk", "util-linux", "util-linux"),
        "wimlib-imagex" => ("wimtools", "/usr/bin/wimlib-imagex", "wimlib"),
        _ => return match m {
            // dnf et zypper savent installer « le paquet qui fournit /usr/bin/x ».
            Manager::Dnf | Manager::Zypper => Some(format!("/usr/bin/{t}")),
            _ => None,
        },
    };
    Some(match m {
        Manager::Apt => row.0,
        Manager::Dnf | Manager::Zypper => row.1,
        Manager::Pacman => row.2,
    }
    .to_string())
}

/// Ce que l'installation doit faire pour un besoin : un paquet (ou une capacité rpm) à installer, ou un
/// fichier à chercher dans la liste des fichiers des paquets (pacman -F, apt-file).
#[derive(Clone, Debug, PartialEq)]
pub enum Spec {
    Install(String),
    /// Expression rationnelle d'un chemin (sans le « / » du début).
    File(String),
}

fn regex_escape(s: &str) -> String {
    s.chars().map(|c| if "\\.+*?()|[]{}^$".contains(c) { format!("\\{c}") } else { c.to_string() }).collect()
}

/// Traduit un besoin pour ce gestionnaire.
pub fn spec_for(n: &Need, m: Manager) -> Option<Spec> {
    let rpm = matches!(m, Manager::Dnf | Manager::Zypper);
    Some(match n {
        Need::Tool(t) => {
            let first = t.split('|').next().unwrap_or(t);
            match tool_package(first, m) {
                Some(p) => Spec::Install(p),
                None => Spec::File(format!("usr/bin/{}$", regex_escape(first))),
            }
        }
        Need::Package(p) => Spec::Install(p.clone()),
        Need::PkgConfig(p) if rpm => Spec::Install(format!("pkgconfig({p})")),
        Need::PkgConfig(p) => Spec::File(format!("(usr/lib/|usr/share/|usr/lib/[^/]+/|usr/lib64/)pkgconfig/{}\\.pc$", regex_escape(p))),
        Need::CMake(c) if rpm => Spec::Install(format!("cmake({c})")),
        Need::CMake(c) => Spec::File(format!("cmake/{}/({}Config|{}-config)\\.cmake$", regex_escape(c), regex_escape(c), regex_escape(&c.to_lowercase()))),
        // dnf et zypper cherchent le chemin dans la liste des fichiers des paquets (aussi un niveau plus
        // bas : « freetype2/ft2build.h »).
        Need::Header(h) if rpm => Spec::File(format!("usr/include/{h}")),
        Need::Header(h) => Spec::File(format!("usr/include/([^/]+/)?{}$", regex_escape(h))),
        Need::Library(l) if rpm => Spec::File(format!("usr/lib64/lib{l}.so")),
        Need::Library(l) => Spec::File(format!("usr/lib/([^/]+/)?lib{}\\.so$", regex_escape(l))),
    })
}

/// Script (lancé en administrateur) qui installe ce qu'il faut. Chaque paquet est essayé ; ceux qui ne
/// sont pas trouvés sont dits (« TAMGA: introuvable : … ») sans arrêter les autres.
pub fn install_script(specs: &[Spec], m: Manager) -> String {
    let installs: Vec<String> = specs.iter().filter_map(|s| if let Spec::Install(p) = s { Some(sq(p)) } else { None }).collect();
    let files: Vec<String> = specs.iter().filter_map(|s| if let Spec::File(f) = s { Some(sq(f)) } else { None }).collect();
    let mut s = String::from("#!/bin/sh\n# Script écrit par TAMGA : outils et bibliothèques pour fabriquer un programme.\nP=\"\"\n");
    s.push_str(&format!("I={}\nF={}\n", sq(&installs.join(" ")), sq(&files.join(" "))));
    match m {
        Manager::Apt => {
            s.push_str("export DEBIAN_FRONTEND=noninteractive\necho \"TAMGA: apt-get update\"\napt-get update -q || true\n");
            if !files.is_empty() {
                s.push_str("echo \"TAMGA: apt-file\"\napt-get install -y -q apt-file >/dev/null && apt-file update >/dev/null 2>&1 || true\n");
                s.push_str(&format!(
                    "for f in {}; do p=$(apt-file search -l --regexp \"/$f\" 2>/dev/null | head -n1); if [ -n \"$p\" ]; then P=\"$P $p\"; else echo \"TAMGA: introuvable : $f\"; fi; done\n",
                    files.join(" ")
                ));
            }
            s.push_str(&format!("for p in {} $P; do apt-get install -y -q --no-install-recommends \"$p\" || echo \"TAMGA: introuvable : $p\"; done\n", installs.join(" ")));
        }
        Manager::Dnf => {
            if !files.is_empty() {
                s.push_str(&format!(
                    "for f in {}; do p=$(dnf -q repoquery --whatprovides \"/$f\" --qf '%{{name}}\\n' 2>/dev/null | grep . | head -n1); [ -n \"$p\" ] || p=$(dnf -q repoquery --whatprovides \"/usr/include/*/${{f#usr/include/}}\" --qf '%{{name}}\\n' 2>/dev/null | grep . | head -n1); if [ -n \"$p\" ]; then P=\"$P $p\"; else echo \"TAMGA: introuvable : $f\"; fi; done\n",
                    files.join(" ")
                ));
            }
            s.push_str(&format!(
                "for p in {} $P; do dnf install -y -q \"$p\" || echo \"TAMGA: introuvable : $p\"; done\n",
                installs.join(" ")
            ));
        }
        Manager::Zypper => {
            s.push_str(&format!(
                "for p in {}; do zypper --non-interactive install --no-recommends \"$p\" || echo \"TAMGA: introuvable : $p\"; done\n",
                installs.join(" ")
            ));
            if !files.is_empty() {
                // 1) le chemin exact dans la liste des fichiers des paquets ; 2) un paquet « -devel » qui a
                // un fichier de ce nom ; 3) les dépôts d'openSUSE n'ont souvent pas la liste complète des
                // fichiers : noms devinés (« ncurses.h » → pkgconfig(ncurses), ncurses-devel…), gardés
                // quand le fichier est là après.
                s.push_str(&ZYPPER_FILES.replace("@FILES@", &files.join(" ")));
            }
        }
        Manager::Pacman => {
            if !files.is_empty() {
                s.push_str("echo \"TAMGA: pacman -Fy\"\npacman -Fy --noconfirm >/dev/null 2>&1 || true\n");
                s.push_str(&format!(
                    "for f in {}; do p=$(pacman -Fqx \"$f\" 2>/dev/null | head -n1 | sed 's#.*/##'); if [ -n \"$p\" ]; then P=\"$P $p\"; else echo \"TAMGA: introuvable : $f\"; fi; done\n",
                    files.join(" ")
                ));
            }
            s.push_str(&format!("for p in {} $P; do pacman -S --needed --noconfirm \"$p\" || echo \"TAMGA: introuvable : $p\"; done\n", installs.join(" ")));
        }
    }
    s.push_str("exit 0\n");
    s
}

/// Recherche des fichiers avec zypper (voir install_script).
const ZYPPER_FILES: &str = r#"for f in @FILES@; do
  p=$(zypper --non-interactive --xmlout search --file-list --match-exact "/$f" 2>/dev/null | grep -o 'name="[^"]*"' | head -n1 | cut -d'"' -f2)
  [ -n "$p" ] || p=$(zypper --non-interactive --xmlout search --file-list "${f##*/}" 2>/dev/null | grep -o 'name="[^"]*-devel"' | head -n1 | cut -d'"' -f2)
  if [ -n "$p" ] && zypper --non-interactive install --no-recommends "$p"; then continue; fi
  b=${f#usr/include/}; b=${b#usr/lib64/lib}
  n=${b##*/}; n=${n%%.*}
  d=""; case "$b" in */*) d=${b%%/*} ;; esac
  case "$n" in ft2build) n=freetype2 ;; curses) n=ncurses ;; jpeglib) n=libjpeg ;; gif_lib) n=giflib ;; Xlib) n=x11 ;; esac
  ok=""
  for c in $(echo "$n $d" | tr 'A-Z' 'a-z'); do
    for q in "pkgconfig($c)" "pkgconfig(lib$c)" "$c-devel" "lib$c-devel"; do
      if zypper --non-interactive install --no-recommends "$q" >/dev/null 2>&1; then
        echo "TAMGA: $q"
        if [ -e "/$f" ] || ls /usr/include/*/"${f#usr/include/}" >/dev/null 2>&1; then ok=1; break 2; fi
      fi
    done
  done
  [ -n "$ok" ] || echo "TAMGA: introuvable : $f"
done
"#;

/// Installe ce qui manque (avec pkexec ou sudo). Retourne les besoins qui manquent encore après.
pub fn install(needs: &[Need], m: Manager, elevation: crate::install::Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<Vec<Need>> {
    let specs: Vec<Spec> = needs.iter().filter_map(|n| spec_for(n, m)).collect();
    if specs.is_empty() {
        return Ok(needs.to_vec());
    }
    let dir = tempfile::Builder::new().prefix("tamga-outils-").tempdir()?;
    let script = dir.path().join("installer.sh");
    std::fs::write(&script, install_script(&specs, m))?;
    let mut argv: Vec<String> = vec!["sh".into(), script.to_string_lossy().into_owned()];
    if !crate::install::is_root() {
        match elevation {
            crate::install::Elevation::Pkexec => {
                if which("pkexec").is_none() {
                    bail!("err.no_pkexec");
                }
                argv.insert(0, "pkexec".into());
            }
            crate::install::Elevation::Sudo => argv.insert(0, "sudo".into()),
        }
    }
    let plan = crate::install::InstallPlan { display: argv.join(" "), argv };
    let code = crate::install::run(&plan, on_line)?;
    if code != 0 {
        bail!("err.builddeps_failed: {code}");
    }
    Ok(needs.iter().filter(|n| !satisfied(n, m)).cloned().collect())
}

/// Ce qui manque, parmi des besoins (déjà là : laissés).
pub fn missing(wanted: &[Wanted], m: Manager) -> Vec<Wanted> {
    wanted.iter().filter(|w| !satisfied(&w.need, m)).cloned().collect()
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

    fn needs(w: &[Wanted]) -> Vec<Need> {
        w.iter().map(|w| w.need.clone()).collect()
    }

    #[test]
    fn cmake_meson_configure() {
        let cm = "project(x)\nfind_package(PkgConfig REQUIRED)\nfind_package(Threads)\nfind_package(ZLIB REQUIRED)\nfind_package(SDL2 REQUIRED)\nfind_package(Qt6 REQUIRED COMPONENTS Widgets Network)\nfind_package(Foo QUIET)\npkg_check_modules(GTK REQUIRED IMPORTED_TARGET gtk+-3.0>=3.22 glib-2.0)\npkg_check_modules(OPT optional-lib)\nmy_find_package(Nope)\n";
        let d = project(&[("CMakeLists.txt", cm)]);
        let r = crate::recipe::detect(d.path());
        let n = needs(&from_project(d.path(), &r, Manager::Dnf));
        for want in [Need::PkgConfig("zlib".into()), Need::CMake("SDL2".into()), Need::CMake("Qt6Widgets".into()), Need::CMake("Qt6Network".into()), Need::PkgConfig("gtk+-3.0".into()), Need::PkgConfig("glib-2.0".into()), Need::Tool("pkg-config".into())] {
            assert!(n.contains(&want), "{want:?} : {n:?}");
        }
        for not in [Need::CMake("Threads".into()), Need::CMake("Foo".into()), Need::PkgConfig("optional-lib".into()), Need::CMake("Nope".into())] {
            assert!(!n.contains(&not), "{not:?} : {n:?}");
        }
        let d = project(&[("meson.build", "project('x', 'c')\ngtk = dependency('gtk4', version: '>= 4.10')\nm = dependency('m')\nopt = dependency('libnotify', required: false)\nthreads = dependency('threads')\n")]);
        let r = crate::recipe::detect(d.path());
        assert_eq!(needs(&from_project(d.path(), &r, Manager::Apt)).iter().filter(|n| matches!(n, Need::PkgConfig(_))).cloned().collect::<Vec<_>>(), vec![Need::PkgConfig("gtk4".into())]);
        let d = project(&[("configure.ac", "AC_INIT([x],[1])\nAC_PROG_CXX\nPKG_CHECK_MODULES([DEPS], [ncursesw >= 6 libevent])\nPKG_CHECK_MODULES([OPT], [libsystemd], [have=yes], [have=no])\n")]);
        let r = crate::recipe::detect(d.path());
        let n = needs(&from_project(d.path(), &r, Manager::Pacman));
        assert!(n.contains(&Need::PkgConfig("ncursesw".into())) && n.contains(&Need::PkgConfig("libevent".into())) && n.contains(&Need::Tool("c++".into())), "{n:?}");
        assert!(!n.contains(&Need::PkgConfig("libsystemd".into())), "facultatif : {n:?}");
    }

    #[test]
    fn packaging_files() {
        let control = "Source: x\nBuild-Depends: debhelper-compat (= 13),\n libgtk-3-dev (>= 3.22),\n cmake | cmake3,\n pkgconf <!nocheck>,\n libfoo-dev:native [amd64]\n\nPackage: x\nDepends: libgtk-3-0\n";
        assert_eq!(debian_build_depends(control), vec!["libgtk-3-dev", "cmake", "pkgconf", "libfoo-dev"]);
        let spec = "Name: x\nBuildRequires: gcc-c++, cmake >= 3.16\nBuildRequires: pkgconfig(gtk+-3.0) %{?_isa}\nBuildRequires:  desktop-file-utils\n%if 0\nBuildRequires: (a or b)\n%endif\n";
        assert_eq!(spec_build_requires(spec), vec!["gcc-c++", "cmake", "pkgconfig(gtk+-3.0)", "desktop-file-utils"]);
        let pkgbuild = "pkgname=x\ndepends=('gtk3' \"sdl2>=2.0\")\nmakedepends=(cmake\n  ninja # comment\n  'qt6-tools')\n";
        assert_eq!(pkgbuild_array(pkgbuild, "makedepends"), vec!["cmake", "ninja", "qt6-tools"]);
        assert_eq!(pkgbuild_array(pkgbuild, "depends"), vec!["gtk3", "sdl2"]);
        let d = project(&[("CMakeLists.txt", "project(x)"), ("debian/control", control), ("x.spec", spec), ("PKGBUILD", pkgbuild)]);
        let r = crate::recipe::detect(d.path());
        let apt = needs(&from_project(d.path(), &r, Manager::Apt));
        assert!(apt.contains(&Need::Package("libgtk-3-dev".into())) && !apt.contains(&Need::Package("gcc-c++".into())));
        let dnf = needs(&from_project(d.path(), &r, Manager::Dnf));
        assert!(dnf.contains(&Need::Package("pkgconfig(gtk+-3.0)".into())) && !dnf.contains(&Need::Package("libgtk-3-dev".into())));
        let arch = needs(&from_project(d.path(), &r, Manager::Pacman));
        assert!(arch.contains(&Need::Package("qt6-tools".into())) && arch.contains(&Need::Package("gtk3".into())));
    }

    #[test]
    fn documentation_lines() {
        let d = project(&[("README.md", "```\nsudo apt install -y libgtk-3-dev libsdl2-dev\nsudo dnf install gtk3-devel SDL2-devel\nsudo pacman -S --needed sdl2\nmkdir build && cd build && cmake .. && make && sudo make install\n```\n")]);
        let r = crate::recipe::detect(d.path());
        assert_eq!(needs(&from_project(d.path(), &r, Manager::Apt)).into_iter().filter(|n| matches!(n, Need::Package(_))).collect::<Vec<_>>(), vec![Need::Package("libgtk-3-dev".into()), Need::Package("libsdl2-dev".into())]);
        assert_eq!(needs(&from_project(d.path(), &r, Manager::Dnf)).into_iter().filter(|n| matches!(n, Need::Package(_))).collect::<Vec<_>>(), vec![Need::Package("gtk3-devel".into()), Need::Package("SDL2-devel".into())]);
        assert_eq!(needs(&from_project(d.path(), &r, Manager::Pacman)).into_iter().filter(|n| matches!(n, Need::Package(_))).collect::<Vec<_>>(), vec![Need::Package("sdl2".into())]);
    }

    #[test]
    fn build_logs() {
        let log = "checking for GTK... no\nconfigure: error: Package requirements (gtk+-3.0 >= 3.22) were not met:\n\nNo package 'gtk+-3.0' found\n\
            Package 'xkbcommon', required by 'gdk-3.0', not found\n\
            Package libnotify was not found in the pkg-config search path.\n\
            Run-time dependency libadwaita-1 found: NO (tried pkgconfig and cmake)\n\
            meson.build:12:6: ERROR: Dependency \"gtk4\" not found, tried pkgconfig\n\
              Could not find a package configuration file provided by \"Qt6\" with any of\n\
            Could NOT find ZLIB (missing: ZLIB_LIBRARY ZLIB_INCLUDE_DIR)\n\
            Could NOT find Lua (missing: LUA_LIBRARIES)\n\
            src/main.c:3:10: fatal error: SDL2/SDL.h: No such file or directory\n\
            make: cc: No such file or directory\n\
            make[2]: g++: Command not found\n\
            src/x.cpp:1:10: fatal error: 'boost/asio.hpp' file not found\n\
            -- No CMAKE_CXX_COMPILER could be found.\n\
            The system library `glib-2.0` required by crate `glib-sys` was not found.\n\
            ./build.sh: line 3: meson: command not found\n\
            sh: 1: autoreconf: not found\n\
            env: 'python3': No such file or directory\n\
            /usr/bin/ld: cannot find -lImlib2: No such file or directory\n\
            /usr/bin/ld: cannot find -lXft\n";
        let n = needs(&from_log(log));
        for want in [
            Need::PkgConfig("gtk+-3.0".into()),
            Need::PkgConfig("xkbcommon".into()),
            Need::PkgConfig("libnotify".into()),
            Need::PkgConfig("libadwaita-1".into()),
            Need::PkgConfig("gtk4".into()),
            Need::CMake("Qt6".into()),
            Need::PkgConfig("zlib".into()),
            Need::CMake("Lua".into()),
            Need::Header("SDL2/SDL.h".into()),
            Need::Header("boost/asio.hpp".into()),
            Need::Tool("c++".into()),
            Need::PkgConfig("glib-2.0".into()),
            Need::Tool("meson".into()),
            Need::Tool("autoreconf".into()),
            Need::Tool("python3".into()),
            Need::Tool("cc".into()),
            Need::Tool("g++".into()),
            Need::Library("Imlib2".into()),
            Need::Library("Xft".into()),
        ] {
            assert!(n.contains(&want), "{want:?} : {n:?}");
        }
    }

    #[test]
    fn specs_and_scripts() {
        assert_eq!(spec_for(&Need::PkgConfig("gtk+-3.0".into()), Manager::Dnf), Some(Spec::Install("pkgconfig(gtk+-3.0)".into())));
        assert_eq!(spec_for(&Need::CMake("Qt6Widgets".into()), Manager::Zypper), Some(Spec::Install("cmake(Qt6Widgets)".into())));
        assert_eq!(spec_for(&Need::Header("SDL2/SDL.h".into()), Manager::Dnf), Some(Spec::File("usr/include/SDL2/SDL.h".into())));
        assert_eq!(spec_for(&Need::Tool("ninja".into()), Manager::Apt), Some(Spec::Install("ninja-build".into())));
        assert_eq!(spec_for(&Need::Tool("c++".into()), Manager::Dnf), Some(Spec::Install("gcc-c++".into())));
        assert_eq!(spec_for(&Need::Tool("qmake6|qmake-qt5|qmake".into()), Manager::Pacman), Some(Spec::Install("qt6-base".into())));
        assert_eq!(spec_for(&Need::Tool("xmllint".into()), Manager::Dnf), Some(Spec::Install("/usr/bin/xmllint".into())));
        assert_eq!(spec_for(&Need::Tool("xmllint".into()), Manager::Pacman), Some(Spec::File("usr/bin/xmllint$".into())));
        let Some(Spec::File(re)) = spec_for(&Need::PkgConfig("gtk+-3.0".into()), Manager::Apt) else { panic!() };
        assert!(re.ends_with("pkgconfig/gtk\\+-3\\.0\\.pc$"), "{re}");
        for m in [Manager::Apt, Manager::Dnf, Manager::Zypper, Manager::Pacman] {
            let specs: Vec<Spec> = [Need::PkgConfig("gtk+-3.0".into()), Need::Tool("cmake".into()), Need::Header("SDL2/SDL.h".into()), Need::CMake("Qt6".into())].iter().filter_map(|n| spec_for(n, m)).collect();
            let s = install_script(&specs, m);
            let d = tempfile::tempdir().unwrap();
            let p = d.path().join("s.sh");
            std::fs::write(&p, &s).unwrap();
            let out = std::process::Command::new("sh").arg("-n").arg(&p).output().unwrap();
            assert!(out.status.success(), "{m:?}\n{s}\n{}", String::from_utf8_lossy(&out.stderr));
            assert!(s.contains("cmake"), "{s}");
        }
    }

    #[test]
    fn already_there() {
        // Des outils que ce système a forcément.
        assert!(satisfied(&Need::Tool("sh".into()), Manager::Apt));
        assert!(!satisfied(&Need::Tool("outil-qui-n-existe-pas".into()), Manager::Apt));
        assert!(!satisfied(&Need::Header("en-tete-qui-n-existe-pas.h".into()), Manager::Apt));
    }
}
