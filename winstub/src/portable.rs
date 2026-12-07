//! Programme portable : les fichiers sont extraits une seule fois dans
//! %LOCALAPPDATA%\TAMGA\portable\<nom>-<empreinte>, puis le programme est lancé avec les
//! arguments reçus. Rien n'est installé : ni raccourci, ni registre.
//! Portable launcher: extract once to a cache folder, then run.

use crate::lang::t;
use crate::logic::{self, Opts};
use crate::win;
use std::path::{Path, PathBuf};
use tamga_sfx::{Footer, Manifest};
use windows::Win32::System::Console::{AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE};

fn cache_dir(man: &Manifest) -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let tag = if man.content_hash.len() >= 16 { man.content_hash[..16].to_string() } else { logic::folder_name(&man.version) };
    base.join("TAMGA").join("portable").join(format!("{}-{}", logic::folder_name(&man.id), tag))
}

/// Extrait les fichiers s'ils ne le sont pas déjà. Retourne le dossier.
pub fn prepare(exe: &Path, footer: &Footer, man: &Manifest) -> Result<PathBuf, String> {
    let dir = cache_dir(man);
    let mark = dir.join(".tamga-complete");
    if mark.exists() {
        return Ok(dir);
    }
    let tmp = dir.with_extension(format!("part-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let all: Vec<String> = man.components.iter().map(|c| c.id.clone()).collect();
    logic::extract(exe, footer, man, &all, &tmp, &mut |_, _, _| {}).map_err(|e| e.to_string())?;
    std::fs::write(tmp.join(".tamga-complete"), &man.version).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&dir);
    if std::fs::rename(&tmp, &dir).is_err() {
        // Un autre lancement l'a fait au même moment : on garde le sien.
        let _ = std::fs::remove_dir_all(&tmp);
        if !mark.exists() {
            return Err(format!("{} : impossible de préparer le dossier", dir.display()));
        }
    }
    Ok(dir)
}

pub fn run(exe: &Path, footer: &Footer, man: &Manifest, _opts: &Opts) -> i32 {
    let offered = man.offered_languages();
    let sys = win::ui_lang();
    let lang = if offered.iter().any(|o| o == sys) { sys } else { "en" };
    let dir = match prepare(exe, footer, man) {
        Ok(d) => d,
        Err(e) => {
            win::error(None, &t(lang, "portable_error", &[("name", &man.name), ("error", &e)]), &man.name);
            return 2;
        }
    };
    // Programme en ligne de commande : on se rattache au terminal qui nous a lancé.
    let console = man.launch.console;
    let mut use_conout = false;
    if console {
        let has_out = unsafe { GetStdHandle(STD_OUTPUT_HANDLE).map(|h| !h.is_invalid() && !h.0.is_null()).unwrap_or(false) };
        if !has_out && unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_ok() {
            use_conout = true;
        }
    }
    let rel = if console { man.launch.console_exe.clone().unwrap_or_else(|| man.launch.exe.clone()) } else { man.launch.exe.clone() };
    let mut cmd = std::process::Command::new(dir.join(&rel));
    cmd.args(man.launch.args.iter().map(|a| logic::subst(a, &dir)));
    cmd.args(std::env::args().skip(1));
    // Le programme sait d'où il a été lancé (TAMGA s'en sert pour se mettre à jour).
    cmd.env("TAMGA_PORTABLE_EXE", exe);
    if use_conout {
        if let Ok(o) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
            if let Ok(e) = o.try_clone() {
                cmd.stderr(e);
            }
            cmd.stdout(o);
        }
        if let Ok(i) = std::fs::OpenOptions::new().read(true).open("CONIN$") {
            cmd.stdin(i);
        }
    }
    match cmd.status() {
        Ok(s) => s.code().unwrap_or(0),
        Err(e) => {
            win::error(None, &t(lang, "portable_error", &[("name", &man.name), ("error", &format!("{} : {e}", dir.join(&rel).display()))]), &man.name);
            1
        }
    }
}
