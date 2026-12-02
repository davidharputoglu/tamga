//! Désinstallation : le désinstallateur se copie dans le dossier temporaire (il ne peut pas
//! s'effacer lui-même), puis supprime les fichiers, raccourcis et entrées du registre notés
//! lors de l'installation.
//! Uninstallation from a temporary copy of uninstall.exe.

use crate::lang::t;
use crate::logic::{self, Opts, Record, RECORD_FILE, UNINSTALLER};
use crate::win;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use tamga_sfx::Manifest;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn run(exe: &Path, man: &Manifest, opts: &Opts) -> i32 {
    let dir = opts.uninstall_from.clone().unwrap_or_else(|| exe.parent().map(Path::to_path_buf).unwrap_or_default());
    let rec: Record = std::fs::read(dir.join(RECORD_FILE)).ok().and_then(|d| serde_json::from_slice(&d).ok()).unwrap_or_else(|| Record {
        id: man.id.clone(),
        name: man.name.clone(),
        version: man.version.clone(),
        lang: win::ui_lang().to_string(),
        dir: dir.clone(),
        ..Default::default()
    });
    let lang = if rec.lang.is_empty() { win::ui_lang().to_string() } else { rec.lang.clone() };
    let name = rec.name.clone();
    let title = t(&lang, "uninstall_title", &[("name", &name)]);

    // 1er temps : depuis le dossier du programme → copie temporaire, puis relance.
    if opts.uninstall_from.is_none() {
        if !opts.silent && !opts.confirmed && !win::ask(None, &t(&lang, "uninstall_confirm", &[("name", &name)]), &title, &lang) {
            return 3;
        }
        let mut args: Vec<String> = vec![format!("/UNINSTALL_FROM={}", dir.display()), "/CONFIRMED".into()];
        if opts.silent {
            args.push("/S".into());
        }
        // Installé pour tous les utilisateurs : il faut les droits d'administrateur.
        if rec.all_users && !win::is_admin() {
            let mut up = vec!["/CONFIRMED".to_string()];
            if opts.silent {
                up.push("/S".into());
            }
            return match win::run_elevated(exe, &win::join_args(&up), None) {
                Some(code) => code as i32,
                None => 5,
            };
        }
        let tmp = std::env::temp_dir().join(format!("tamga-uninstall-{}-{}.exe", rec.id, std::process::id()));
        if std::fs::copy(exe, &tmp).is_err() {
            // Impossible de copier : on désinstalle d'ici (le désinstallateur restera).
            return uninstall(&rec, &lang, &title, opts.silent, None);
        }
        // On ne l'attend pas : uninstall.exe doit être fermé pour que la copie puisse l'effacer.
        return match std::process::Command::new(&tmp).args(&args).spawn() {
            Ok(_) => 0,
            Err(_) => uninstall(&rec, &lang, &title, opts.silent, None),
        };
    }
    // 2e temps : la copie temporaire supprime tout, puis s'efface après sa fin.
    uninstall(&rec, &lang, &title, opts.silent, Some(exe.to_path_buf()))
}

fn uninstall(rec: &Record, lang: &str, title: &str, silent: bool, self_temp: Option<PathBuf>) -> i32 {
    let errors = remove(rec);
    if !silent {
        if errors.is_empty() {
            win::info(None, &t(lang, "uninstall_done", &[("name", &rec.name)]), title, lang);
        } else {
            let list = errors.iter().take(8).cloned().collect::<Vec<_>>().join("\n");
            win::info(None, &t(lang, "uninstall_partial", &[("name", &rec.name), ("error", &list)]), title, lang);
        }
    }
    if let Some(me) = self_temp {
        // Efface la copie temporaire quelques secondes après la fin.
        let cmd = format!("ping -n 3 127.0.0.1 >nul & del /f /q {}", logic::quote(&me.to_string_lossy()));
        let _ = std::process::Command::new("cmd.exe").args(["/d", "/c"]).raw_arg(&cmd).creation_flags(CREATE_NO_WINDOW).spawn();
    }
    if errors.is_empty() {
        0
    } else {
        4
    }
}

/// Supprime tout ce qui a été installé. Retourne les éléments qui n'ont pas pu l'être.
pub fn remove(rec: &Record) -> Vec<String> {
    let mut errors = Vec::new();
    let dir = &rec.dir;
    for f in &rec.files {
        let p = dir.join(f);
        if p.exists() && std::fs::remove_file(&p).is_err() {
            errors.push(p.display().to_string());
        }
        let _ = std::fs::remove_file(p.with_extension("old-tamga"));
    }
    // uninstall.exe vient de se fermer : on réessaie quelques secondes.
    for f in [RECORD_FILE, UNINSTALLER] {
        let p = dir.join(f);
        for _ in 0..30 {
            if !p.exists() || std::fs::remove_file(&p).is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }
    for s in &rec.shortcuts {
        let _ = std::fs::remove_file(s);
    }
    // Types de fichiers : on rend l'ancienne valeur si elle existait.
    let classes = format!("{}\\Software\\Classes", if rec.all_users { "HKLM" } else { "HKCU" });
    for (ext, prev) in &rec.assoc {
        let key = format!("{classes}\\{ext}");
        let ours = format!("TAMGA.{}{}", rec.id, ext);
        if win::reg_get(&key, "").as_deref() == Some(ours.as_str()) {
            if prev.is_empty() {
                win::reg_delete(&key);
            } else {
                let _ = win::reg_set(&key, &[("", win::Val::Str(prev))]);
            }
        }
    }
    for k in &rec.registry {
        win::reg_delete(k);
    }
    if !rec.assoc.is_empty() {
        win::notify_assoc();
    }
    // Dossiers vides, des plus profonds au dossier du programme.
    let mut dirs = Vec::new();
    collect_dirs(dir, &mut dirs);
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        let _ = std::fs::remove_dir(d);
    }
    let _ = std::fs::remove_dir(dir);
    errors
}

fn collect_dirs(d: &Path, out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                collect_dirs(&p, out);
                out.push(p);
            }
        }
    }
}
