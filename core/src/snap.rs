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
use crate::tree::{Entry, Kind, Tree};
use anyhow::{bail, Result};
use backhand::{FilesystemReader, InnerNode};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufReader, Read};
use std::path::Path;

/// Lanceur ajouté par TAMGA à la racine du Snap (sa présence dit aussi « fait par TAMGA »).
const LAUNCHER: &str = "tamga-launch";
/// Bibliothèques ajoutées par TAMGA.
const LIBS: &str = "usr/lib/tamga";
/// Points de montage des plateformes (Snap fermé GTK) : vides dans le Snap, sans rien à relire.
const PLATFORM_DIRS: [&str; 2] = ["gnome-platform", "gpu-2404"];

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

/// Bibliothèques de la pile GTK / GNOME, fournies par le contenu « gnome-46-2404 » d'un Snap fermé
/// et par la base org.gnome.Platform d'un Flatpak : on ne les ajoute pas au paquet.
pub(crate) fn gnome_stack(so: &str) -> bool {
    const P: &[&str] = &[
        "libgtk-3.", "libgdk-3.", "libgtk-4.", "libadwaita-1.", "libgdk_pixbuf-2.0.", "libpango-1.0.", "libpangocairo-1.0.",
        "libpangoft2-1.0.", "libpangoxft-1.0.", "libcairo.", "libcairo-gobject.", "libcairo-script-interpreter.", "libatk-1.0.",
        "libatk-bridge-2.0.", "libatspi.", "libepoxy.", "libgraphene-1.0.", "librsvg-2.", "libglib-2.0.", "libgobject-2.0.",
        "libgio-2.0.", "libgmodule-2.0.", "libgthread-2.0.", "libharfbuzz", "libfribidi.", "libpixman-1.", "libfontconfig.",
        "libfreetype.", "libX", "libxcb", "libxkbcommon", "libwayland-", "libpng16.", "libjpeg.", "libtiff.", "libthai.",
        "libdatrie.", "libgraphite2.", "libdbus-1.", "libjson-glib-1.0.", "libsoup-3.0.", "libepoxy",
    ];
    P.iter().any(|p| so.starts_with(p))
}

/// Le programme utilise-t-il GTK (3 ou 4) ?
pub(crate) fn uses_gtk(needed: &BTreeMap<String, BTreeSet<String>>) -> bool {
    needed.keys().any(|so| so.starts_with("libgtk-3.") || so.starts_with("libgtk-4.") || so.starts_with("libadwaita-1.") || so.starts_with("libgdk-3."))
}

/// Ce que demande l'écriture d'un Snap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SnapMode {
    /// Le programme voit tout le système (comme une AppImage) ; installé avec --classic.
    #[default]
    Classic,
    /// Dans son bac à sable, sur la base core24 (Ubuntu 24.04) : le même sur toutes les distributions.
    Strict,
}

/// Bibliothèques ajoutées à un Snap fermé : celles d'Ubuntu 24.04 (la base core24), prises dans
/// ses dépôts officiels — ou sur cet ordinateur s'il est lui-même un Ubuntu 24.04 (Linux Mint 22…).
struct StrictLibs {
    added: usize,
    missing: Vec<String>,
    /// Bibliothèques prises sur cet ordinateur faute d'Internet (système plus ancien qu'Ubuntu 24.04).
    from_host_offline: bool,
}

fn strict_libs(app: &mut Tree, arch: &str, sys: &crate::distro::SystemInfo, skip: &dyn Fn(&str) -> bool) -> Result<StrictLibs> {
    use crate::appimage::is_glibc;
    let host = crate::version::canonical_arch(&sys.arch);
    let elf = crate::elf::scan(app);
    let mut r = StrictLibs { added: 0, missing: Vec::new(), from_host_offline: false };
    if elf.needed.is_empty() {
        return Ok(r);
    }
    let host_glibc = sys.glibc.clone().unwrap_or_default();
    // Un Ubuntu 24.04 (ou dérivé) a exactement les bibliothèques de core24.
    let host_is_noble = !cfg!(windows) && host == arch && host_glibc == "2.39" && sys.family == Some(crate::model::Family::Debian);
    let host_older = !cfg!(windows) && host == arch && !host_glibc.is_empty() && crate::elf::version_cmp(&host_glibc, "2.39").is_le();
    let ld = if host == arch && !cfg!(windows) { Some(crate::distro::LdCache::load()) } else { None };
    let machine = elf.machine.clone().unwrap_or_else(|| arch.to_string());
    let repos = crate::repos::ubuntu_noble_repos(&machine);
    let mut fetcher = crate::repos::Fetcher::new(std::sync::Arc::new(|_: &str, _: &str| {}));
    let mut todo: Vec<String> = elf.needed.keys().cloned().collect();
    let mut done: BTreeSet<String> = elf.provided.clone();
    let add = |app: &mut Tree, so: &str, path: &Path| -> Result<Vec<String>> {
        let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let mut f = std::fs::File::open(&real)?;
        let b = app.store.add_reader(&mut f)?;
        app.insert(&format!("{LIBS}/{so}"), Entry::file(b, 0o755, 0));
        Ok(crate::bundle::scan_lib(&real).map(|i| i.needed.keys().cloned().collect()).unwrap_or_default())
    };
    while let Some(so) = todo.pop() {
        if !done.insert(so.clone()) || is_glibc(&so) || skip(&so) {
            continue;
        }
        // 1. Cet ordinateur est un Ubuntu 24.04 : ses bibliothèques sont celles de core24.
        if host_is_noble {
            if let Some(p) = ld.as_ref().and_then(|l| l.find(&so, elf.is64)) {
                todo.extend(add(app, &so, Path::new(&p))?);
                r.added += 1;
                continue;
            }
        }
        // 2. Dans les dépôts d'Ubuntu 24.04 (empreinte SHA-256 vérifiée).
        if !fetcher.offline() {
            if let Some((lib, info)) = crate::bundle::find_library(&mut fetcher, &repos, &so, elf.is64, &machine, &[], Some("2.39")) {
                add(app, &so, Path::new(&lib.path))?;
                todo.extend(info.needed.keys().cloned());
                r.added += 1;
                continue;
            }
        }
        // 3. Hors ligne : celle de cet ordinateur, s'il n'est pas plus récent qu'Ubuntu 24.04.
        if fetcher.offline() && host_older {
            if let Some(p) = ld.as_ref().and_then(|l| l.find(&so, elf.is64)) {
                todo.extend(add(app, &so, Path::new(&p))?);
                r.added += 1;
                r.from_host_offline = true;
                continue;
            }
        }
        r.missing.push(so);
    }
    if !r.missing.is_empty() {
        crate::vlog!("snap", "bibliothèques introuvables pour core24 : {}", r.missing.join(", "));
        if fetcher.offline() && !host_older && !host_is_noble {
            bail!("err.snap_strict_offline");
        }
    }
    Ok(r)
}

/// Dossiers du programme cherchés à une place fixe (/usr/share/<prog>, /usr/lib/<prog>, /opt/<prog>…) :
/// dans un Snap fermé, ces chemins sont ceux de la base ; un « layout » les relie à ceux du Snap.
fn layouts(tree: &Tree, arch: &str) -> Vec<String> {
    const SHARED: &[&str] = &[
        "applications", "icons", "pixmaps", "doc", "doc-base", "man", "info", "locale", "metainfo", "appdata", "mime", "bash-completion",
        "zsh", "fish", "lintian", "menu", "desktop-directories", "dbus-1", "polkit-1", "licenses", "help", "fonts", "glib-2.0",
        "gnome", "themes", "sounds", "X11", "xml", "perl5", "perl", "gettext", "thumbnailers", "mime-info", "application-registry",
        "gtk-doc", "vala", "pkgconfig", "aclocal", "cmake", "common-licenses", "zoneinfo", "misc", "terminfo", "tabset",
    ];
    let multi = multiarch(arch);
    let mut out: BTreeSet<String> = BTreeSet::new();
    for (p, e) in tree.entries.iter() {
        if !matches!(e.kind, Kind::Dir) {
            continue;
        }
        let parts: Vec<&str> = p.split('/').collect();
        let keep = match parts.as_slice() {
            ["usr", "share", x] => !SHARED.contains(x),
            ["usr", "lib", x] => *x != multi && *x != "tamga" && !x.starts_with("python") && !["systemd", "udev", "sysusers.d", "tmpfiles.d", "modules-load.d", "debug", "pkgconfig", "mime"].contains(x),
            ["usr", "lib", m, x] => *m == multi && !["pkgconfig", "cmake", "gdk-pixbuf-2.0", "gio", "gtk-3.0", "gtk-4.0", "dri", "girepository-1.0", "qt5", "qt6"].contains(x),
            ["usr", "libexec", _] | ["opt", _] => true,
            ["etc", x] => !["xdg", "default", "systemd", "udev", "profile.d", "sudoers.d", "apparmor.d", "ld.so.conf.d", "logrotate.d", "cron.d", "init.d", "modprobe.d", "sysctl.d", "dbus-1", "bash_completion.d", "alternatives", "skel", "security", "pam.d", "fonts", "X11", "sysconfig"].contains(x),
            _ => false,
        };
        if keep {
            out.insert(format!("/{p}"));
        }
    }
    out.into_iter().collect()
}

/// Écrit le Snap. Retourne les avertissements.
pub fn write(meta: &Metadata, tree: &Tree, glibc: Option<&str>, out: &Path, sys: &crate::distro::SystemInfo, mode: SnapMode) -> Result<Vec<String>> {
    let arch = crate::version::canonical_arch(&meta.arch);
    let arch = if arch == "noarch" { crate::version::canonical_arch(&sys.arch) } else { arch };
    let Some(sarch) = snap_arch(&arch) else { bail!("err.snap_arch: {arch}") };
    if mode == SnapMode::Strict && sarch == "i386" {
        // core24 n'existe pas pour les PC 32 bits.
        bail!("err.snap_arch: {arch}");
    }
    if mode == SnapMode::Strict {
        // Programme fait pour une glibc plus récente que celle de core24 (2.39) : il ne démarrerait pas.
        if let Some(g) = glibc.filter(|g| crate::elf::version_cmp(g, "2.39").is_gt()) {
            bail!("err.snap_strict_glibc: {g}");
        }
    }
    let Some((main, desktop_path)) = main_program(tree, meta) else { bail!("err.snap_no_program") };
    let name = snap_name(&meta.name);
    let mut app = tree.clone_shallow();
    let di = desktop_and_icon(tree, meta, &main, desktop_path)?;
    let multi = multiarch(&arch);
    let elf0 = crate::elf::scan(tree);
    // Programme GTK à fenêtres, dans un Snap fermé : GTK et ses compagnons viennent du contenu
    // « gnome-46-2404 » (téléchargé par snapd à l'installation, partagé entre les Snaps).
    let gnome = mode == SnapMode::Strict && uses_gtk(&elf0.needed);
    let mut warnings = Vec::new();
    match mode {
        SnapMode::Classic => {
            warnings.push("warn.snap_made".to_string());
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
        }
        SnapMode::Strict => {
            warnings.push("warn.snap_strict_made".to_string());
            let skip = |so: &str| gnome && gnome_stack(so);
            let libs = strict_libs(&mut app, &arch, sys, &skip)?;
            if libs.added > 0 {
                warnings.push(format!("warn.snap_strict_libs: {}", libs.added));
            }
            if libs.from_host_offline {
                warnings.push("warn.snap_strict_host_libs".into());
            }
            if !libs.missing.is_empty() {
                warnings.push(format!("warn.selfcontained_missing: {}", libs.missing.len()));
            }

            if elf0.needed.keys().any(|so| so.starts_with("libQt5") || so.starts_with("libQt6")) {
                warnings.push("warn.snap_strict_qt".into());
            }
            if gnome {
                // Points de montage des plateformes de Snap : GNOME (GTK…) et gpu-2404 (Mesa, X11).
                for d in PLATFORM_DIRS {
                    app.insert(d, Entry::dir(0o755, 0));
                }
            }
        }
    }
    // Lanceur : chemins du Snap (et de GNOME), puis le programme principal.
    let gnome_env = if gnome {
        format!(
            "G=\"$S/gnome-platform\"\n\
             export LD_LIBRARY_PATH=\"$G/usr/lib/{multi}:$G/usr/lib:$G/lib/{multi}:$LD_LIBRARY_PATH\"\n\
             export PATH=\"$PATH:$G/usr/bin\"\n\
             export XDG_DATA_DIRS=\"$S/usr/share:$G/usr/share:/usr/share\"\n\
             export XDG_CONFIG_DIRS=\"$G/etc/xdg:$S/etc/xdg:${{XDG_CONFIG_DIRS:-/etc/xdg}}\"\n\
             export FONTCONFIG_PATH=\"$G/etc/fonts\"\nexport FONTCONFIG_FILE=\"$G/etc/fonts/fonts.conf\"\n\
             export XKB_CONFIG_ROOT=\"$G/usr/share/X11/xkb\"\nexport XLOCALEDIR=\"$G/usr/share/X11/locale\"\n\
             export GIO_MODULE_DIR=\"$G/usr/lib/{multi}/gio/modules\"\n\
             export GTK_PATH=\"$G/usr/lib/{multi}/gtk-3.0\"\n\
             export LIBGL_DRIVERS_PATH=\"$G/usr/lib/{multi}/dri\"\n\
             export __EGL_VENDOR_LIBRARY_DIRS=\"$G/usr/share/glvnd/egl_vendor.d\"\n\
             C=\"${{XDG_CACHE_HOME:-$SNAP_USER_DATA/.cache}}/tamga\"; mkdir -p \"$C\" 2>/dev/null\n\
             # Modules d'images de GTK (icônes) : liste refaite pour les chemins de ce Snap.\n\
             Q=\"$G/usr/lib/{multi}/gdk-pixbuf-2.0/gdk-pixbuf-query-loaders\"\n\
             if [ -x \"$Q\" ]; then GDK_PIXBUF_MODULEDIR=\"$G/usr/lib/{multi}/gdk-pixbuf-2.0/2.10.0/loaders\" \"$Q\" > \"$C/loaders.cache\" 2>/dev/null && export GDK_PIXBUF_MODULE_FILE=\"$C/loaders.cache\"; fi\n\
             # Réglages GSettings : ceux de GNOME et ceux du programme, réunis.\n\
             if [ -d \"$S/usr/share/glib-2.0/schemas\" ] && [ -x \"$G/usr/bin/glib-compile-schemas\" ]; then\n\
             \x20 mkdir -p \"$C/schemas\"; cp \"$G\"/usr/share/glib-2.0/schemas/*.xml \"$S\"/usr/share/glib-2.0/schemas/*.xml \"$C/schemas/\" 2>/dev/null\n\
             \x20 \"$G/usr/bin/glib-compile-schemas\" \"$C/schemas\" 2>/dev/null && export GSETTINGS_SCHEMA_DIR=\"$C/schemas\"\n\
             else export GSETTINGS_SCHEMA_DIR=\"$G/usr/share/glib-2.0/schemas\"; fi\n"
        )
    } else {
        String::new()
    };
    let launcher = format!(
        "#!/bin/sh\n# Lanceur créé par TAMGA / launcher created by TAMGA\n\
         S=\"${{SNAP:-$(dirname \"$(readlink -f \"$0\")\")}}\"\n\
         export PATH=\"$S/usr/bin:$S/usr/sbin:$S/bin:$PATH\"\n\
         export LD_LIBRARY_PATH=\"$S/{LIBS}:$S/usr/lib:$S/usr/lib/{multi}:$S/usr/lib64:$S/lib/{multi}${{LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}}\"\n\
         export XDG_DATA_DIRS=\"$S/usr/share:${{XDG_DATA_DIRS:-/usr/local/share:/usr/share}}\"\n\
         {gnome_env}{electron}\
         # Plateforme graphique gpu-2404 (Mesa, bibliothèques X11) : son lanceur prépare ses chemins.\n\
         W=\"$S/gpu-2404/bin/gpu-2404-provider-wrapper\"; [ -x \"$W\" ] || W=\n\
         exec $W \"$S/${{TAMGA_MAIN:-{main}}}\" \"$@\"\n",
        electron = crate::electron::launcher_flag(&format!("$S/${{TAMGA_MAIN:-{main}}}"))
    );
    app.add_file_bytes(LAUNCHER, launcher.as_bytes(), 0o755, 0)?;
    // meta/snap.yaml
    let summary: String = {
        let s = if meta.summary.trim().is_empty() { name.clone() } else { meta.summary.trim().to_string() };
        s.chars().take(78).collect()
    };
    let description = if meta.description.trim().is_empty() { summary.clone() } else { meta.description.trim().to_string() };
    // snapd accepte 4096 caractères au plus.
    let description: String = description.chars().take(4000).collect();
    let desc_block: String = description.lines().map(|l| format!("  {}\n", l.trim_end())).collect();
    let mut yaml = format!(
        "name: {name}\nversion: {}\nsummary: {}\ndescription: |\n{desc_block}base: core24\nconfinement: {}\ngrade: stable\narchitectures:\n  - {sarch}\n",
        yq(&snap_version(meta)),
        yq(&summary),
        if mode == SnapMode::Strict { "strict" } else { "classic" }
    );
    // Accès d'un Snap fermé : dossier personnel, clés USB, réseau, fenêtres, son, et (à brancher
    // soi-même) la liste des programmes en cours (system-observe).
    let mut plugs = vec!["home", "removable-media", "network", "network-bind", "desktop", "desktop-legacy", "x11", "wayland", "opengl", "audio-playback", "unity7", "system-observe"];
    if gnome {
        plugs.push("gsettings");
    }
    // Programme Electron / Chromium : sa mémoire partagée (/dev/shm) et ses processus d'aide passent par
    // « browser-support » (branché d'office), comme pour les Snaps Electron de snapcraft.
    if crate::electron::is_chromium(tree, &main) {
        plugs.push("browser-support");
    }
    // Une commande par programme du paquet : le principal (« nom ») et les autres (« nom.prog »).
    yaml.push_str("apps:\n");
    for (app_name, prog) in snap_apps(tree, &name, &main) {
        yaml.push_str(&format!("  {app_name}:\n    command: {LAUNCHER}\n"));
        if prog != main {
            yaml.push_str(&format!("    environment:\n      TAMGA_MAIN: {prog}\n"));
        }
        if mode == SnapMode::Strict {
            yaml.push_str(&format!("    plugs: [{}]\n", plugs.join(", ")));
        }
    }
    if mode == SnapMode::Strict {
        if gnome {
            // Comme l'extension GNOME de snapcraft : plateforme GNOME et plateforme graphique (Mesa,
            // bibliothèques X11, qui ne sont plus dans la plateforme GNOME depuis core24).
            yaml.push_str(
                "plugs:\n  gnome-46-2404:\n    interface: content\n    target: $SNAP/gnome-platform\n    default-provider: gnome-46-2404\n\
                 \x20 gpu-2404:\n    interface: content\n    target: $SNAP/gpu-2404\n    default-provider: mesa-2404\n",
            );
        }
        let lay = layouts(tree, &arch);
        if !lay.is_empty() || gnome {
            yaml.push_str("layout:\n");
            for l in &lay {
                yaml.push_str(&format!("  {l}:\n    bind: $SNAP{l}\n"));
            }
            if gnome {
                yaml.push_str(
                    "  /usr/share/libdrm:\n    bind: $SNAP/gpu-2404/libdrm\n\
                     \x20 /usr/share/drirc.d:\n    symlink: $SNAP/gpu-2404/drirc.d\n\
                     \x20 /usr/share/X11/XErrorDB:\n    symlink: $SNAP/gpu-2404/X11/XErrorDB\n",
                );
            }
        }
    }
    app.add_file_bytes("meta/snap.yaml", yaml.as_bytes(), 0o644, 0)?;
    // meta/gui : entrée de menu (pour un programme à fenêtres) et icône.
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

/// Programmes du paquet à offrir comme commandes : le principal sous le nom du Snap, les autres
/// sous leur nom (« xeyes » → commande « x11-apps.xeyes »).
fn snap_apps(tree: &Tree, name: &str, main: &str) -> Vec<(String, String)> {
    let mut out = vec![(name.to_string(), main.to_string())];
    let mut seen: BTreeSet<String> = [name.to_string()].into_iter().collect();
    for (p, e) in tree.entries.iter() {
        let Kind::File(_) = e.kind else { continue };
        let dir_ok = ["usr/bin/", "usr/sbin/", "bin/", "sbin/", "usr/games/"].iter().any(|d| p.starts_with(d) && !p[d.len()..].contains('/'));
        if !dir_ok || e.mode & 0o111 == 0 || p == main {
            continue;
        }
        let file = p.rsplit('/').next().unwrap_or(p);
        // Nom d'application de Snap : lettres, chiffres, tirets.
        let mut a = String::new();
        for c in file.chars() {
            let c = if c.is_ascii_alphanumeric() { c } else { '-' };
            if !(c == '-' && (a.is_empty() || a.ends_with('-'))) {
                a.push(c);
            }
        }
        let a = a.trim_end_matches('-').to_string();
        if a.is_empty() || !seen.insert(a.clone()) {
            continue;
        }
        out.push((a, p.clone()));
        if out.len() >= 40 {
            break;
        }
    }
    out
}

/// Confinement déclaré par un Snap (« classic », « strict », « devmode »).
pub fn confinement(path: &Path) -> Option<String> {
    let fs = FilesystemReader::from_reader(BufReader::new(std::fs::File::open(path).ok()?)).ok()?;
    let node = fs.files().find(|n| n.fullpath.to_string_lossy().trim_start_matches('/') == "meta/snap.yaml")?;
    let InnerNode::File(f) = &node.inner else { return None };
    let mut v = Vec::new();
    fs.file(f).reader().read_to_end(&mut v).ok()?;
    parse_yaml(&String::from_utf8_lossy(&v)).get("confinement").and_then(Yaml::str).map(String::from).or(Some("strict".into()))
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
            if rel == LAUNCHER || rel == "meta" || rel.starts_with("meta/") || rel == LIBS || rel.starts_with(&format!("{LIBS}/")) || PLATFORM_DIRS.contains(&rel) {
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
        write(&pkg.meta, &pkg.tree, None, &out, &sys, SnapMode::Classic).unwrap();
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

    /// Snap fermé : confinement strict, accès déclarés, dossiers du programme reliés (layouts).
    #[test]
    fn strict_snap() {
        let d = tempfile::tempdir().unwrap();
        let pkg = sample();
        let out = d.path().join("bonjour-strict.snap");
        let sys = crate::distro::SystemInfo { arch: "x86_64".into(), ..Default::default() };
        let w = write(&pkg.meta, &pkg.tree, None, &out, &sys, SnapMode::Strict).unwrap();
        assert!(w.iter().any(|x| x == "warn.snap_strict_made"), "{w:?}");
        assert_eq!(confinement(&out).as_deref(), Some("strict"));
        let fs = FilesystemReader::from_reader(BufReader::new(std::fs::File::open(&out).unwrap())).unwrap();
        let node = fs.files().find(|n| n.fullpath.to_string_lossy() == "/meta/snap.yaml").unwrap();
        let InnerNode::File(f) = &node.inner else { panic!() };
        let mut v = Vec::new();
        fs.file(f).reader().read_to_end(&mut v).unwrap();
        let text = String::from_utf8(v).unwrap();
        let y = parse_yaml(&text);
        assert_eq!(y.get("confinement").and_then(Yaml::str), Some("strict"));
        assert_eq!(y.get("base").and_then(Yaml::str), Some("core24"));
        let plugs = y.get("apps").unwrap().get("bonjour").unwrap().get("plugs").unwrap().strings();
        assert!(plugs.contains(&"home".to_string()) && plugs.contains(&"x11".to_string()), "{plugs:?}");
        // /usr/share/bonjour est relié au Snap ; /usr/share/applications ne l'est pas.
        let lay = y.get("layout").unwrap();
        assert_eq!(lay.get("/usr/share/bonjour").unwrap().get("bind").and_then(Yaml::str), Some("$SNAP/usr/share/bonjour"));
        assert!(lay.get("/usr/share/applications").is_none());
        assert!(y.get("plugs").is_none(), "pas de GTK : pas de contenu GNOME");
        assert!(!plugs.contains(&"browser-support".to_string()));
        // Le Snap classique, lui, garde --classic à l'installation.
        assert_eq!(confinement(&d.path().join("absent.snap")), None);

        // Programme Electron (chrome-sandbox à côté de lui) : accès « browser-support », et --no-sandbox.
        let mut pkg = sample();
        pkg.tree.add_file_bytes("usr/bin/chrome-sandbox", b"\x7fELF", 0o4755, 0).unwrap();
        let out = d.path().join("bonjour-electron.snap");
        write(&pkg.meta, &pkg.tree, None, &out, &sys, SnapMode::Strict).unwrap();
        let fs = FilesystemReader::from_reader(BufReader::new(std::fs::File::open(&out).unwrap())).unwrap();
        let text = |path: &str| {
            let node = fs.files().find(|n| n.fullpath.to_string_lossy() == path).unwrap();
            let InnerNode::File(f) = &node.inner else { panic!() };
            let mut v = Vec::new();
            fs.file(f).reader().read_to_end(&mut v).unwrap();
            String::from_utf8(v).unwrap()
        };
        let y = parse_yaml(&text("/meta/snap.yaml"));
        let plugs = y.get("apps").unwrap().get("bonjour").unwrap().get("plugs").unwrap().strings();
        assert!(plugs.contains(&"browser-support".to_string()), "{plugs:?}");
        assert!(text("/tamga-launch").contains("--no-sandbox"));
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
