//! TamgaPort.exe : le menu des programmes portables d'une clé USB, et leur lanceur.
//! TamgaPort.exe: menu of the portable programs on a USB drive, and their launcher.
//!
//!   TamgaPort.exe                     menu (liste des programmes du dossier TamgaPort) ;
//!   TamgaPort.exe "<programme>" …     lance ce programme directement, avec ces arguments.

use crate::lang::t;
use crate::portrun::{self, Places, Registry};
use crate::{ui, win};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tamga_sfx::port::{self, Base, PortApp};
use windows::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
use windows::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, JobObjectBasicAccountingInformation, QueryInformationJobObject, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION};
use windows::Win32::System::Threading::{GetCurrentProcess, GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

/// Le registre par reg.exe (présent sur tous les Windows).
struct RegExe;

fn reg(args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("reg.exe").args(args).creation_flags(0x0800_0000).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).to_string())
}

impl Registry for RegExe {
    fn exists(&self, key: &str) -> bool {
        reg(&["query", key]).is_some()
    }
    fn export(&self, key: &str, file: &Path) -> bool {
        reg(&["export", key, &file.to_string_lossy(), "/y"]).is_some()
    }
    fn import(&self, file: &Path) -> bool {
        reg(&["import", &file.to_string_lossy()]).is_some()
    }
    fn delete(&self, key: &str) -> bool {
        reg(&["delete", key, "/f"]).is_some()
    }
    fn subkeys(&self, key: &str) -> Vec<String> {
        let me = key.to_lowercase();
        reg(&["query", key])
            .map(|o| {
                o.lines()
                    .map(str::trim_end)
                    .filter(|l| l.starts_with("HKEY_"))
                    .map(|l| l.replacen("HKEY_CURRENT_USER", "HKCU", 1).replacen("HKEY_LOCAL_MACHINE", "HKLM", 1))
                    .filter(|k| k.to_lowercase() != me)
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn places() -> Places {
    let mut bases = BTreeMap::new();
    for b in Base::all() {
        if let Some(v) = std::env::var_os(b.env()).filter(|v| !v.is_empty()) {
            bases.insert(b, PathBuf::from(v));
        }
    }
    Places { bases, temp: std::env::temp_dir() }
}

fn label(a: &PortApp) -> String {
    if a.version.is_empty() {
        a.name.clone()
    } else {
        format!("{} {}", a.name, a.version)
    }
}

pub fn run(exe: &Path, args: &[String]) -> i32 {
    let lang = win::ui_lang();
    let root = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    let apps = portrun::apps(&root);
    // « TamgaPort.exe "7-Zip" fichier.7z » : lancé directement.
    if let Some(first) = args.first() {
        let want = first.to_lowercase();
        let found = apps.iter().find(|(d, a)| a.name.to_lowercase() == want || d.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase() == want));
        return match found {
            Some((d, a)) => launch(d, a, &args[1..], lang),
            None => {
                win::error(None, &t(lang, "port_unknown", &[("name", first)]), port::NAME);
                2
            }
        };
    }
    if apps.is_empty() {
        win::info(None, &t(lang, "port_none", &[("port", port::NAME)]), port::NAME, lang);
        return 0;
    }
    let names: Vec<String> = apps.iter().map(|(_, a)| label(a)).collect();
    while let Some(i) = ui::pick(port::NAME, &t(lang, "port_prompt", &[]), &names, &t(lang, "port_launch", &[]), &t(lang, "port_close", &[])) {
        let (d, a) = &apps[i];
        launch(d, a, &[], lang);
    }
    0
}

/// Le lancement précédent de ce programme tourne-t-il encore sur cet ordinateur ?
fn busy(work: &Path) -> bool {
    let Some(pid) = std::fs::read_to_string(work.join("pid")).ok().and_then(|s| s.trim().parse::<u32>().ok()) else { return false };
    if pid == std::process::id() {
        return false;
    }
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut code = 0u32;
        let alive = GetExitCodeProcess(h, &mut code).is_ok() && code == STILL_ACTIVE.0 as u32;
        let _ = CloseHandle(h);
        alive
    }
}

fn launch(dir: &Path, app: &PortApp, extra: &[String], lang: &str) -> i32 {
    let places = places();
    let reg = RegExe;
    let work = portrun::work_dir(&places, dir);
    if busy(&work) {
        win::error(None, &t(lang, "port_busy", &[("name", &app.name)]), port::NAME);
        return 2;
    }
    if let Err(e) = portrun::prepare(dir, &places, &reg, win::is_admin()) {
        let _ = portrun::finish(dir, &places, &reg);
        win::error(None, &t(lang, "portable_error", &[("name", &app.name), ("error", &e)]), port::NAME);
        return 2;
    }
    let _ = std::fs::write(work.join("pid"), std::process::id().to_string());
    let app_files = dir.join("App");
    let code = run_waiting(&app_files.join(&app.exe), app.args.iter().map(|a| a.replace("{app}", &app_files.to_string_lossy())).chain(extra.iter().cloned()).collect(), &app_files)
        .unwrap_or_else(|e| {
            win::error(None, &t(lang, "portable_error", &[("name", &app.name), ("error", &e)]), port::NAME);
            1
        });
    if let Err(e) = portrun::finish(dir, &places, &reg) {
        win::error(None, &t(lang, "port_save_error", &[("name", &app.name), ("error", &e)]), port::NAME);
    }
    code
}

/// Lance le programme et attend qu'il soit fermé, lui et les programmes qu'il a lancés (un
/// « job » de Windows qui contient ce menu : ses enfants y entrent d'office).
fn run_waiting(exe: &Path, args: Vec<String>, cwd: &Path) -> Result<i32, String> {
    unsafe {
        let job = CreateJobObjectW(None, windows::core::PCWSTR::null()).ok();
        let in_job = job.is_some_and(|j| AssignProcessToJobObject(j, GetCurrentProcess()).is_ok());
        let status = std::process::Command::new(exe).args(&args).current_dir(cwd).status().map_err(|e| format!("{} : {e}", exe.display()))?;
        if let (Some(j), true) = (job, in_job) {
            loop {
                let mut info = JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
                let ok = QueryInformationJobObject(j, JobObjectBasicAccountingInformation, &mut info as *mut _ as *mut _, std::mem::size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32, None).is_ok();
                // Ce menu est le dernier processus du job : tout ce que le programme a lancé est fermé.
                if !ok || info.ActiveProcesses <= 1 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        }
        if let Some(j) = job {
            let _ = CloseHandle(j);
        }
        Ok(status.code().unwrap_or(0))
    }
}
