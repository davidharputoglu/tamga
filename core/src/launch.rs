//! Lancer un programme qui vient d'être installé, depuis son entrée de menu (.desktop), sans terminal.
//! Start a program that was just installed, from its menu entry (.desktop), without a terminal.

use anyhow::{anyhow, bail, Result};
use std::path::Path;
use std::process::{Command, Stdio};

/// Ligne « Exec= » d'un fichier .desktop → programme et arguments. Les codes %f, %u, %i… (fichiers,
/// adresses, icône) sont retirés ; « %% » donne « % ».
pub fn exec_args(exec: &str) -> Vec<String> {
    // 1. Échappements propres aux fichiers .desktop (\s, \n, \t, \r, \\).
    let mut text = String::new();
    let mut it = exec.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.peek().copied() {
                Some('s') => text.push(' '),
                Some('n') => text.push('\n'),
                Some('t') => text.push('\t'),
                Some('r') => text.push('\r'),
                Some('\\') => text.push('\\'),
                _ => {
                    text.push('\\');
                    continue;
                }
            }
            it.next();
        } else {
            text.push(c);
        }
    }
    // 2. Arguments séparés par des espaces ; entre guillemets, « \ » protège le caractère suivant.
    let mut args = Vec::new();
    let mut cur = String::new();
    let (mut quoted, mut started) = (false, false);
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            '\\' if quoted => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            ' ' | '\t' | '\n' if !quoted => {
                if started || !cur.is_empty() {
                    args.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            _ => cur.push(c),
        }
    }
    if started || !cur.is_empty() {
        args.push(cur);
    }
    // 3. Codes de champ : retirés (un argument qui n'était qu'un code disparaît).
    args.into_iter()
        .filter_map(|a| {
            let mut out = String::new();
            let mut only_code = a.starts_with('%');
            let mut cs = a.chars().peekable();
            while let Some(c) = cs.next() {
                if c == '%' {
                    match cs.next() {
                        Some('%') => {
                            out.push('%');
                            only_code = false;
                        }
                        Some(_) => {}
                        None => out.push('%'),
                    }
                } else {
                    out.push(c);
                    only_code = false;
                }
            }
            if only_code && out.is_empty() {
                None
            } else {
                Some(out)
            }
        })
        .collect()
}

/// TAMGA lui-même en AppImage : ses variables ne doivent pas passer au programme lancé.
pub fn clean_env(c: &mut Command) {
    if std::env::var_os("APPIMAGE").is_some() {
        for k in ["LD_LIBRARY_PATH", "LD_PRELOAD", "APPIMAGE", "APPDIR", "OWD", "ARGV0", "GTK_PATH", "GIO_MODULE_DIR", "PYTHONHOME", "PYTHONPATH", "QT_PLUGIN_PATH", "GSETTINGS_SCHEMA_DIR"] {
            c.env_remove(k);
        }
    }
}

/// Lance le programme d'une entrée de menu, détaché de TAMGA (il reste ouvert si TAMGA se ferme).
pub fn desktop(path: &Path) -> Result<()> {
    let text = std::fs::read_to_string(path).map_err(|_| anyhow!("err.launch_none"))?;
    let f = crate::appimage::desktop_fields(&text);
    let Some(exec) = f.get("Exec").filter(|e| !e.trim().is_empty()) else { bail!("err.launch_none") };
    if f.get("Terminal").is_some_and(|v| v.eq_ignore_ascii_case("true")) {
        bail!("err.launch_terminal");
    }
    let args = exec_args(exec);
    let Some((prog, rest)) = args.split_first() else { bail!("err.launch_none") };
    crate::vlog!("lancement", "{} : {}", path.display(), args.join(" "));
    let mut c = Command::new(prog);
    c.args(rest).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(dir) = f.get("Path").filter(|p| p.starts_with('/')) {
        c.current_dir(dir);
    }
    clean_env(&mut c);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        c.process_group(0);
    }
    let mut child = c.spawn().map_err(|e| anyhow!("err.launch_failed: {e}"))?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exec_lines() {
        assert_eq!(exec_args("gimp-2.10 %U"), vec!["gimp-2.10"]);
        assert_eq!(exec_args("/opt/super-fusee/superfusee"), vec!["/opt/super-fusee/superfusee"]);
        assert_eq!(exec_args("\"/opt/Mon Jeu/jeu\" --plein-ecran %f"), vec!["/opt/Mon Jeu/jeu", "--plein-ecran"]);
        assert_eq!(exec_args("env GDK_BACKEND=x11 /usr/bin/app --file=%f --pourcent=100%%"), vec!["env", "GDK_BACKEND=x11", "/usr/bin/app", "--file=", "--pourcent=100%"]);
        assert_eq!(exec_args("sh -c \"echo \\\\\"bonjour\\\\\"\""), vec!["sh", "-c", "echo \"bonjour\""]);
        assert_eq!(exec_args("app \"\" x"), vec!["app", "", "x"]);
        assert!(exec_args("  ").is_empty());
    }

    #[test]
    fn launch_desktop_file() {
        let d = tempfile::tempdir().unwrap();
        let mark = d.path().join("lance");
        let script = d.path().join("prog.sh");
        std::fs::write(&script, format!("#!/bin/sh\ntouch '{}'\n", mark.display())).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let entry = d.path().join("prog.desktop");
        std::fs::write(&entry, format!("[Desktop Entry]\nType=Application\nName=Prog\nExec=\"{}\" %U\n", script.display())).unwrap();
        desktop(&entry).unwrap();
        for _ in 0..50 {
            if mark.exists() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(mark.exists(), "le programme n'a pas été lancé");
        std::fs::write(&entry, "[Desktop Entry]\nType=Application\nName=Prog\nExec=htop\nTerminal=true\n").unwrap();
        assert_eq!(desktop(&entry).unwrap_err().to_string(), "err.launch_terminal");
        std::fs::write(&entry, "[Desktop Entry]\nType=Application\nName=Prog\n").unwrap();
        assert_eq!(desktop(&entry).unwrap_err().to_string(), "err.launch_none");
    }
}
