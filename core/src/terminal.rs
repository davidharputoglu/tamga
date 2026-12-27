//! Ouverture d'un terminal qui affiche le journal en direct (mode verbeux).
//! Opening a terminal emulator that follows the verbose log.

use anyhow::{bail, Result};
use serde::Serialize;
use std::process::{Command, Stdio};

/// Comment un terminal reçoit la commande à lancer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    /// `terminal [options] -- sh -c CMD`
    DashDash,
    /// `terminal -e sh -c CMD`
    DashE,
    /// `terminal -x sh -c CMD`
    DashX,
    /// `terminal -e "sh -c 'CMD'"` (une seule chaîne)
    ESingle,
    /// `terminal sh -c CMD`
    Direct,
    /// Le terminal ne sait pas lancer une commande venue d'un autre programme (Hyper) :
    /// il s'ouvre dans le dossier du journal, et la commande est donnée à taper.
    Folder,
}

struct Known {
    id: &'static str,
    label: &'static str,
    bin: &'static str,
    pre: &'static [&'static str],
    style: Style,
}

/// Terminaux connus, du plus courant au moins courant.
const KNOWN: &[Known] = &[
    Known { id: "ptyxis", label: "Ptyxis (GNOME)", bin: "ptyxis", pre: &["--new-window"], style: Style::DashDash },
    Known { id: "kgx", label: "Console (GNOME)", bin: "kgx", pre: &[], style: Style::DashDash },
    Known { id: "gnome-terminal", label: "GNOME Terminal", bin: "gnome-terminal", pre: &[], style: Style::DashDash },
    Known { id: "konsole", label: "Konsole (KDE)", bin: "konsole", pre: &[], style: Style::DashE },
    Known { id: "xfce4-terminal", label: "Xfce Terminal", bin: "xfce4-terminal", pre: &[], style: Style::DashX },
    Known { id: "mate-terminal", label: "MATE Terminal", bin: "mate-terminal", pre: &[], style: Style::DashX },
    Known { id: "tilix", label: "Tilix", bin: "tilix", pre: &[], style: Style::ESingle },
    Known { id: "terminator", label: "Terminator", bin: "terminator", pre: &[], style: Style::DashX },
    Known { id: "kitty", label: "kitty", bin: "kitty", pre: &[], style: Style::Direct },
    Known { id: "alacritty", label: "Alacritty", bin: "alacritty", pre: &[], style: Style::DashE },
    Known { id: "wezterm", label: "WezTerm", bin: "wezterm", pre: &["start"], style: Style::DashDash },
    Known { id: "foot", label: "foot", bin: "foot", pre: &[], style: Style::Direct },
    Known { id: "ghostty", label: "Ghostty", bin: "ghostty", pre: &[], style: Style::DashE },
    Known { id: "qterminal", label: "QTerminal (LXQt)", bin: "qterminal", pre: &[], style: Style::ESingle },
    Known { id: "lxterminal", label: "LXTerminal (LXDE)", bin: "lxterminal", pre: &[], style: Style::ESingle },
    Known { id: "deepin-terminal", label: "Deepin Terminal", bin: "deepin-terminal", pre: &[], style: Style::DashE },
    Known { id: "io.elementary.terminal", label: "Terminal (elementary)", bin: "io.elementary.terminal", pre: &[], style: Style::DashE },
    Known { id: "urxvt", label: "rxvt-unicode", bin: "urxvt", pre: &[], style: Style::DashE },
    Known { id: "st", label: "st", bin: "st", pre: &[], style: Style::DashE },
    Known { id: "xterm", label: "XTerm", bin: "xterm", pre: &["-u8", "-T", "TAMGA"], style: Style::DashE },
    Known { id: "xdg-terminal-exec", label: "xdg-terminal-exec", bin: "xdg-terminal-exec", pre: &[], style: Style::Direct },
    Known { id: "x-terminal-emulator", label: "x-terminal-emulator (Debian)", bin: "x-terminal-emulator", pre: &[], style: Style::DashE },
    // En dernier : Hyper ne peut pas lancer la commande lui-même (voir Style::Folder).
    Known { id: "hyper", label: "Hyper", bin: "hyper", pre: &[], style: Style::Folder },
];

/// Un terminal disponible sur cette machine.
#[derive(Clone, Debug, Serialize)]
pub struct TerminalInfo {
    pub id: String,
    pub label: String,
}

/// Sous Windows, le journal s'affiche dans PowerShell (par défaut), Windows Terminal ou Hyper.
const POWERSHELL: (&str, &str) = ("powershell", "Windows PowerShell");
const WINDOWS_TERMINALS: &[(&str, &str)] = &[POWERSHELL, ("wt", "Windows Terminal"), ("hyper", "Hyper")];

/// Programme d'un terminal de Windows, s'il est installé.
fn windows_exe(id: &str) -> Option<std::path::PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    let found = |p: std::path::PathBuf| p.is_file().then_some(p);
    match id {
        "powershell" => Some("powershell.exe".into()),
        "wt" => local.and_then(|l| found(l.join("Microsoft").join("WindowsApps").join("wt.exe"))),
        "hyper" => local.and_then(|l| found(l.join("Programs").join("Hyper").join("Hyper.exe"))),
        _ => None,
    }
}

/// Terminaux qui existent aussi en AppImage (fichier « Hyper-3.4.1.AppImage » rangé dans
/// ~/Applications, Téléchargements… : pas dans le PATH).
const APPIMAGE_TERMINALS: &[&str] = &["hyper", "wezterm", "ghostty", "kitty", "alacritty"];

/// Où se trouve un terminal connu : nom (dans le PATH) ou chemin, et s'il s'agit d'une AppImage.
fn locate(k: &Known) -> Option<(String, bool)> {
    if crate::distro::which(k.bin).is_some() {
        return Some((k.bin.to_string(), false));
    }
    // Hyper (paquet .rpm ou .deb) s'installe dans /opt/Hyper.
    let extra: &[&str] = if k.id == "hyper" { &["/opt/Hyper/hyper"] } else { &[] };
    if let Some(p) = extra.iter().find(|p| std::path::Path::new(p).is_file()) {
        return Some((p.to_string(), false));
    }
    if APPIMAGE_TERMINALS.contains(&k.id) {
        if let Some(p) = crate::appimages::find_named(k.id) {
            return Some((p.to_string_lossy().into_owned(), true));
        }
    }
    None
}

/// Nom affiché d'un terminal connu (« Hyper (AppImage) »).
fn shown_label(k: &Known, found: Option<&(String, bool)>) -> String {
    match found {
        Some((_, true)) => format!("{} (AppImage)", k.label),
        _ => k.label.to_string(),
    }
}

/// Terminaux installés.
pub fn available() -> Vec<TerminalInfo> {
    if cfg!(windows) {
        return WINDOWS_TERMINALS
            .iter()
            .filter(|(id, _)| windows_exe(id).is_some())
            .map(|(id, label)| TerminalInfo { id: (*id).into(), label: (*label).into() })
            .collect();
    }
    KNOWN
        .iter()
        .filter_map(|k| locate(k).map(|f| TerminalInfo { id: k.id.into(), label: shown_label(k, Some(&f)) }))
        .collect()
}

/// Programme d'un terminal connu s'il est installé (dans le PATH, à son emplacement habituel, ou
/// en AppImage).
fn known_path(k: &Known) -> Option<String> {
    locate(k).map(|(p, _)| p)
}

/// Un terminal connu de TAMGA, installé ou non sur cette machine.
#[derive(Clone, Debug, Serialize)]
pub struct TerminalChoice {
    pub id: String,
    pub label: String,
    pub installed: bool,
}

/// Tous les terminaux que TAMGA sait ouvrir (liste complète, installés en premier).
pub fn all() -> Vec<TerminalChoice> {
    if cfg!(windows) {
        return WINDOWS_TERMINALS
            .iter()
            .map(|(id, label)| TerminalChoice { id: (*id).into(), label: (*label).into(), installed: windows_exe(id).is_some() })
            .collect();
    }
    let mut v: Vec<TerminalChoice> = KNOWN
        .iter()
        .map(|k| {
            let f = locate(k);
            TerminalChoice { id: k.id.into(), label: shown_label(k, f.as_ref()), installed: f.is_some() }
        })
        .collect();
    v.sort_by_key(|c| !c.installed);
    v
}

/// Terminal du bureau en cours (GNOME, KDE, Xfce…), sinon le premier trouvé.
pub fn auto() -> Option<TerminalInfo> {
    if cfg!(windows) {
        return Some(TerminalInfo { id: POWERSHELL.0.into(), label: POWERSHELL.1.into() });
    }
    let desk = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_ascii_lowercase();
    let prefs: &[&str] = if desk.contains("kde") {
        &["konsole"]
    } else if desk.contains("xfce") {
        &["xfce4-terminal"]
    } else if desk.contains("mate") {
        &["mate-terminal"]
    } else if desk.contains("lxqt") {
        &["qterminal"]
    } else if desk.contains("lxde") {
        &["lxterminal"]
    } else if desk.contains("deepin") {
        &["deepin-terminal"]
    } else if desk.contains("pantheon") {
        &["io.elementary.terminal"]
    } else if desk.contains("cinnamon") {
        &["gnome-terminal", "xfce4-terminal"]
    } else if desk.contains("gnome") || desk.contains("unity") || desk.contains("budgie") {
        &["ptyxis", "kgx", "gnome-terminal"]
    } else {
        &[]
    };
    let order = prefs.iter().copied().chain(["xdg-terminal-exec", "x-terminal-emulator"]).chain(KNOWN.iter().map(|k| k.id));
    for id in order {
        // Hyper n'est jamais choisi tout seul : il ne sait pas lancer la commande du journal.
        if let Some(k) = KNOWN.iter().find(|k| k.id == id && k.style != Style::Folder) {
            if let Some(f) = locate(k) {
                return Some(TerminalInfo { id: k.id.into(), label: shown_label(k, Some(&f)) });
            }
        }
    }
    None
}

/// Met une chaîne entre apostrophes pour le shell.
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Commande lancée dans le terminal : un titre, puis le journal en direct.
pub fn follow_command(journal: &str) -> String {
    format!(
        "printf '\\033]0;TAMGA — journal\\007'; \
         echo 'TAMGA — mode verbeux / verbose mode'; \
         echo {j}; echo; \
         exec tail -n 200 -F {j}",
        j = sh_quote(journal)
    )
}

/// Programme et arguments pour lancer `cmd` dans le terminal `id`.
/// `custom` : commande choisie par l'utilisateur ; « {cmd} » y est remplacé par la commande.
fn argv(id: &str, custom: Option<&str>, cmd: &str) -> Result<Vec<String>> {
    if id == "custom" {
        let t = custom.map(str::trim).filter(|s| !s.is_empty());
        let Some(t) = t else { bail!("err.terminal_custom") };
        let inner = format!("sh -c {}", sh_quote(cmd));
        let line = if t.contains("{cmd}") { t.replace("{cmd}", &inner) } else { format!("{t} {inner}") };
        return Ok(vec!["sh".into(), "-c".into(), line]);
    }
    let k = KNOWN.iter().find(|k| k.id == id).ok_or_else(|| anyhow::anyhow!("err.terminal_unknown"))?;
    let mut v: Vec<String> = vec![known_path(k).unwrap_or_else(|| k.bin.to_string())];
    v.extend(k.pre.iter().map(|s| s.to_string()));
    match k.style {
        Style::DashDash => v.extend(["--".into(), "sh".into(), "-c".into(), cmd.into()]),
        Style::DashE => v.extend(["-e".into(), "sh".into(), "-c".into(), cmd.into()]),
        Style::DashX => v.extend(["-x".into(), "sh".into(), "-c".into(), cmd.into()]),
        Style::ESingle => v.extend(["-e".into(), format!("sh -c {}", sh_quote(cmd))]),
        Style::Direct => v.extend(["sh".into(), "-c".into(), cmd.into()]),
        Style::Folder => bail!("err.terminal_unknown"),
    }
    Ok(v)
}

/// Variables mises par une AppImage qui gêneraient les programmes du système.
const APPIMAGE_VARS: &[&str] = &[
    "LD_LIBRARY_PATH", "LD_PRELOAD", "GIO_MODULE_DIR", "GDK_PIXBUF_MODULE_FILE", "GDK_PIXBUF_MODULEDIR", "GTK_PATH",
    "GTK_EXE_PREFIX", "GTK_DATA_PREFIX", "GTK_IM_MODULE_FILE", "GSETTINGS_SCHEMA_DIR", "PYTHONHOME", "PYTHONPATH",
    "PERLLIB", "QT_PLUGIN_PATH", "GST_PLUGIN_SYSTEM_PATH", "GST_PLUGIN_SYSTEM_PATH_1_0",
];

/// Ouvre le terminal (`id` : « auto », un terminal connu, ou « custom ») sur le journal.
/// Retourne le nom du terminal utilisé.
/// Terminal ouvert : son nom et, s'il n'a pas pu lancer la commande lui-même (Hyper), la commande
/// que l'utilisateur doit taper dans la fenêtre (déjà ouverte dans le dossier du journal).
#[derive(Clone, Debug, Serialize)]
pub struct Opened {
    pub name: String,
    pub typed: Option<String>,
}

/// Commande à coller pour suivre le journal (chemin complet : le terminal peut s'ouvrir ailleurs
/// que dans le dossier du journal).
fn typed_command(journal: &str) -> String {
    if cfg!(windows) {
        format!("powershell -NoProfile -Command \"Get-Content -Encoding UTF8 -Tail 200 -Wait -LiteralPath '{}'\"", journal.replace('\'', "''"))
    } else {
        format!("tail -n 200 -F {}", sh_quote(journal))
    }
}

fn journal_dir(journal: &str) -> String {
    std::path::Path::new(journal).parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_else(|| ".".into())
}

/// Ouvre un terminal qui suit le journal.
pub fn open(id: &str, custom: Option<&str>, journal: &str) -> Result<Opened> {
    if cfg!(windows) {
        return open_windows(id, journal);
    }
    let (id, label) = if id == "auto" || id.is_empty() {
        let a = auto().ok_or_else(|| anyhow::anyhow!("err.no_terminal"))?;
        (a.id, a.label)
    } else if id == "custom" {
        ("custom".to_string(), custom.unwrap_or("").to_string())
    } else {
        (id.to_string(), KNOWN.iter().find(|k| k.id == id).map(|k| shown_label(k, locate(k).as_ref())).unwrap_or_default())
    };
    // Terminal en AppImage, téléchargé sans être rendu exécutable.
    if let Some((p, true)) = KNOWN.iter().find(|k| k.id == id).and_then(locate) {
        if let Err(e) = crate::appimages::make_executable(std::path::Path::new(&p)) {
            crate::vlog!("terminal", "{p} : {e}");
        }
    }
    let folder = KNOWN.iter().find(|k| k.id == id).filter(|k| k.style == Style::Folder);
    let v = match folder {
        Some(k) => vec![known_path(k).unwrap_or_else(|| k.bin.to_string()), journal_dir(journal)],
        None => argv(&id, custom, &follow_command(journal))?,
    };
    crate::vlog!("terminal", "ouverture : {}", v.iter().map(|a| if a.contains(' ') { sh_quote(a) } else { a.clone() }).collect::<Vec<_>>().join(" "));
    let mut c = Command::new(&v[0]);
    c.args(&v[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if folder.is_some() {
        c.current_dir(journal_dir(journal));
    }
    if std::env::var_os("APPIMAGE").is_some() {
        for k in APPIMAGE_VARS {
            c.env_remove(k);
        }
    }
    c.spawn().map_err(|e| anyhow::anyhow!("err.terminal_failed: {e}"))?;
    Ok(Opened { name: label, typed: folder.map(|_| typed_command(journal)) })
}

/// Script PowerShell qui suit le journal.
fn powershell_script(journal: &str) -> String {
    format!(
        "$Host.UI.RawUI.WindowTitle = 'TAMGA'; [Console]::OutputEncoding = [Text.Encoding]::UTF8; \
         Get-Content -Encoding UTF8 -Tail 200 -Wait -LiteralPath '{}'",
        journal.replace('\'', "''")
    )
}

/// Windows : PowerShell (par défaut), Windows Terminal ou Hyper.
fn open_windows(id: &str, journal: &str) -> Result<Opened> {
    let id = if id.is_empty() || id == "auto" || id == "custom" { POWERSHELL.0 } else { id };
    let label = WINDOWS_TERMINALS.iter().find(|(i, _)| *i == id).map(|(_, l)| l.to_string()).unwrap_or_else(|| POWERSHELL.1.into());
    let exe = windows_exe(id).ok_or_else(|| anyhow::anyhow!("err.no_terminal"))?;
    let mut c = Command::new(&exe);
    let mut typed = None;
    match id {
        "wt" => {
            // Script dans un fichier : Windows Terminal coupe sa ligne de commande aux « ; ».
            let ps1 = std::path::Path::new(&journal_dir(journal)).join("tamga-journal.ps1");
            std::fs::write(&ps1, format!("\u{feff}{}\r\n", powershell_script(journal)))?;
            c.args(["-w", "new", "--title", "TAMGA", "powershell.exe", "-NoLogo", "-NoProfile", "-NoExit", "-ExecutionPolicy", "Bypass", "-File"]);
            c.arg(&ps1);
        }
        "hyper" => {
            c.arg(journal_dir(journal)).current_dir(journal_dir(journal));
            typed = Some(typed_command(journal));
        }
        _ => {
            c.args(["-NoLogo", "-NoProfile", "-NoExit", "-Command", &powershell_script(journal)]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                // CREATE_NEW_CONSOLE : TAMGA n'a pas de console à partager.
                c.creation_flags(0x0000_0010);
            }
        }
    }
    crate::vlog!("terminal", "ouverture : {} (journal {journal})", exe.display());
    c.spawn().map_err(|e| anyhow::anyhow!("err.terminal_failed: {e}"))?;
    Ok(Opened { name: label, typed })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_list_contains_every_known_terminal() {
        let all = all();
        if cfg!(windows) {
            assert_eq!(all.len(), WINDOWS_TERMINALS.len());
            return;
        }
        assert_eq!(all.len(), KNOWN.len());
        // Les terminaux installés passent en premier.
        let first_missing = all.iter().position(|c| !c.installed).unwrap_or(all.len());
        assert!(all[first_missing..].iter().all(|c| !c.installed));
        assert_eq!(all.iter().filter(|c| c.installed).count(), available().len());
    }

    #[test]
    fn commands() {
        let cmd = follow_command("/home/a b/.cache/tamga/journal.log");
        assert!(cmd.contains("tail -n 200 -F '/home/a b/.cache/tamga/journal.log'"));
        assert_eq!(argv("gnome-terminal", None, "X").unwrap(), vec!["gnome-terminal", "--", "sh", "-c", "X"]);
        assert_eq!(argv("konsole", None, "X").unwrap(), vec!["konsole", "-e", "sh", "-c", "X"]);
        assert_eq!(argv("tilix", None, "echo 'a'").unwrap(), vec!["tilix", "-e", "sh -c 'echo '\\''a'\\'''"]);
        assert_eq!(argv("custom", Some("myterm --run {cmd}"), "X").unwrap(), vec!["sh", "-c", "myterm --run sh -c 'X'"]);
        assert_eq!(argv("custom", Some("myterm -e"), "X").unwrap()[2], "myterm -e sh -c 'X'");
        assert!(argv("custom", Some("  "), "X").is_err());
        assert!(argv("nope", None, "X").is_err());
        // Hyper ne lance pas de commande : il s'ouvre dans le dossier, la commande est à taper.
        assert!(argv("hyper", None, "X").is_err());
        assert_eq!(journal_dir("/home/a/.cache/tamga/journal.log"), "/home/a/.cache/tamga");
        if !cfg!(windows) {
            assert_eq!(typed_command("/home/a b/.cache/tamga/journal.log"), "tail -n 200 -F '/home/a b/.cache/tamga/journal.log'");
        }
    }
}
