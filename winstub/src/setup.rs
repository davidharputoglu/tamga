//! Installation : sans fenêtre (/S) ou avec l'assistant ; fichiers, désinstallateur,
//! raccourcis, entrée dans « Applications » de Windows, types de fichiers.
//! Installation: files, uninstaller, shortcuts, Apps & features entry, file types.

use crate::logic::{self, Choices, Opts, Record, RECORD_FILE, UNINSTALLER};
use crate::win::{self, Val};
use std::path::{Path, PathBuf};
use tamga_sfx::{Footer, Manifest};
use windows::Win32::UI::Shell::{FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_ProgramFiles, FOLDERID_Programs, FOLDERID_PublicDesktop, FOLDERID_UserProgramFiles};

/// Langue de l'installation : celle demandée, sinon celle de Windows, sinon la première proposée.
pub fn pick_lang(man: &Manifest, wanted: Option<&str>) -> String {
    let offered = man.offered_languages();
    if let Some(w) = wanted.filter(|w| offered.iter().any(|o| o == w)) {
        return w.to_string();
    }
    let sys = win::ui_lang();
    if offered.iter().any(|o| o == sys) {
        sys.to_string()
    } else {
        offered[0].clone()
    }
}

pub fn program_dirs() -> (PathBuf, PathBuf) {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let user = win::known_folder(&FOLDERID_UserProgramFiles).unwrap_or_else(|| local.join("Programs"));
    let pf = win::known_folder(&FOLDERID_ProgramFiles).unwrap_or_else(|| PathBuf::from("C:\\Program Files"));
    (user, pf)
}

pub fn default_choices(man: &Manifest, lang: &str, opts: &Opts) -> Choices {
    let (user, pf) = program_dirs();
    logic::choices(man, lang, opts, &user, &pf)
}

pub fn run(exe: &Path, footer: &Footer, man: &Manifest, opts: &Opts) -> i32 {
    let mut lang = pick_lang(man, opts.lang.as_deref());
    if opts.silent {
        win::com_init();
        let c = default_choices(man, &lang, opts);
        return match install(exe, footer, man, &c, &mut |_, _, _| {}) {
            Ok(_) => 0,
            Err(e) => {
                log_error(man, &e);
                1
            }
        };
    }
    // Choix de la langue (si plusieurs sont proposées et qu'aucune n'est imposée).
    if !opts.elevated && opts.lang.is_none() && man.offered_languages().len() > 1 {
        match crate::ui::choose_language(man, &lang) {
            Some(l) => lang = l,
            None => return 3,
        }
    }
    let c = default_choices(man, &lang, opts);
    crate::ui::wizard(exe, footer, man, c, opts.elevated)
}

fn log_error(man: &Manifest, e: &str) {
    let p = std::env::temp_dir().join(format!("tamga-setup-{}.log", man.id));
    let _ = std::fs::write(p, e);
}

/// Racine du registre : l'ordinateur entier (tous les utilisateurs) ou l'utilisateur.
fn root(all_users: bool) -> &'static str {
    if all_users {
        "HKLM"
    } else {
        "HKCU"
    }
}

pub fn uninstall_key(man: &Manifest, all_users: bool) -> String {
    format!("{}\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\TAMGA-{}", root(all_users), man.id)
}

/// Commande du programme installé : (programme, arguments).
pub fn command(man: &Manifest, dir: &Path) -> (PathBuf, String) {
    let target = dir.join(&man.launch.exe);
    let args: Vec<String> = man.launch.args.iter().map(|a| logic::subst(a, dir)).collect();
    (target, win::join_args(&args))
}

/// Icône des raccourcis : celle du programme, sinon celle du désinstallateur (la même).
pub fn icon_path(man: &Manifest, dir: &Path) -> PathBuf {
    man.icon.as_ref().map(|i| dir.join(i)).filter(|p| p.exists()).unwrap_or_else(|| dir.join(UNINSTALLER))
}

/// Installe. `progress(fait, total, texte)` : texte = fichier copié, ou « :shortcuts »,
/// « :registry » pour les étapes suivantes.
pub fn install(exe: &Path, footer: &Footer, man: &Manifest, c: &Choices, progress: &mut dyn FnMut(u64, u64, &str)) -> Result<Record, String> {
    let dir = &c.dir;
    let files = logic::extract(exe, footer, man, &c.components, dir, progress).map_err(|e| format!("{} : {e}", dir.display()))?;
    logic::write_uninstaller(exe, footer, man, &dir.join(UNINSTALLER)).map_err(|e| format!("{UNINSTALLER} : {e}"))?;
    let mut rec = Record { id: man.id.clone(), name: man.name.clone(), version: man.version.clone(), lang: c.lang.clone(), all_users: c.all_users, dir: dir.clone(), files, ..Default::default() };
    // Enregistré tout de suite : même en cas d'erreur plus loin, la désinstallation est possible.
    save(&rec)?;

    progress(1, 1, ":shortcuts");
    let (target, args) = command(man, dir);
    let icon = icon_path(man, dir);
    let lnk_name = format!("{}.lnk", logic::folder_name(&man.name));
    let description = format!("{} {}", man.name, man.version);
    let mut places = Vec::new();
    if c.start_menu {
        places.push(if c.all_users { &FOLDERID_CommonPrograms } else { &FOLDERID_Programs });
    }
    if c.desktop {
        places.push(if c.all_users { &FOLDERID_PublicDesktop } else { &FOLDERID_Desktop });
    }
    for id in places {
        if let Some(base) = win::known_folder(id) {
            let lnk = base.join(&lnk_name);
            win::shortcut(&lnk, &target, &args, dir, Some(&icon), &description).map_err(|e| format!("{} : {e}", lnk.display()))?;
            rec.shortcuts.push(lnk);
        }
    }
    save(&rec)?;

    progress(1, 1, ":registry");
    let key = uninstall_key(man, c.all_users);
    let un = dir.join(UNINSTALLER);
    let un_cmd = logic::quote(&un.to_string_lossy());
    let quiet = format!("{un_cmd} /S");
    let icon_s = icon.to_string_lossy().to_string();
    let dir_s = dir.to_string_lossy().to_string();
    let size_kb = (dir_size(dir) / 1024).min(u32::MAX as u64) as u32;
    win::reg_set(
        &key,
        &[
            ("DisplayName", Val::Str(&man.name)),
            ("DisplayVersion", Val::Str(&man.version)),
            ("Publisher", Val::Str(&man.publisher)),
            ("URLInfoAbout", Val::Str(&man.url)),
            ("DisplayIcon", Val::Str(&icon_s)),
            ("InstallLocation", Val::Str(&dir_s)),
            ("UninstallString", Val::Str(&un_cmd)),
            ("QuietUninstallString", Val::Str(&quiet)),
            ("NoModify", Val::Dword(1)),
            ("NoRepair", Val::Dword(1)),
            ("EstimatedSize", Val::Dword(size_kb)),
        ],
    )?;
    rec.registry.push(key);

    if c.assoc && !man.associations.is_empty() {
        let classes = format!("{}\\Software\\Classes", root(c.all_users));
        let open = format!("{} {} \"%1\"", logic::quote(&target.to_string_lossy()), args);
        for a in &man.associations {
            let ext = if a.ext.starts_with('.') { a.ext.clone() } else { format!(".{}", a.ext) };
            let prog = format!("TAMGA.{}{}", man.id, ext);
            let desc = Manifest::pick(&a.descriptions, &c.lang).map(str::to_string).unwrap_or_else(|| format!("{} ({ext})", man.name));
            let prev = win::reg_get(&format!("{classes}\\{ext}"), "").filter(|p| *p != prog).unwrap_or_default();
            win::reg_set(&format!("{classes}\\{prog}"), &[("", Val::Str(&desc))])?;
            win::reg_set(&format!("{classes}\\{prog}\\DefaultIcon"), &[("", Val::Str(&format!("{icon_s},0")))])?;
            win::reg_set(&format!("{classes}\\{prog}\\shell\\open\\command"), &[("", Val::Str(&open))])?;
            win::reg_set(&format!("{classes}\\{ext}"), &[("", Val::Str(&prog))])?;
            rec.registry.push(format!("{classes}\\{prog}"));
            rec.assoc.push((ext, prev));
        }
        win::notify_assoc();
    }
    save(&rec)?;
    Ok(rec)
}

fn save(rec: &Record) -> Result<(), String> {
    let p = rec.dir.join(RECORD_FILE);
    std::fs::write(&p, serde_json::to_vec_pretty(rec).unwrap_or_default()).map_err(|e| format!("{} : {e}", p.display()))
}

fn dir_size(d: &Path) -> u64 {
    let mut n = 0;
    if let Ok(rd) = std::fs::read_dir(d) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                n += dir_size(&p);
            } else if let Ok(m) = e.metadata() {
                n += m.len();
            }
        }
    }
    n
}

/// Lance le programme installé (case « Lancer maintenant »).
pub fn launch(man: &Manifest, dir: &Path) {
    let target = dir.join(&man.launch.exe);
    let args: Vec<String> = man.launch.args.iter().map(|a| logic::subst(a, dir)).collect();
    let _ = std::process::Command::new(target).args(args).current_dir(dir).spawn();
}
