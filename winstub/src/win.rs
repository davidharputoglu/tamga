//! Petits outils Windows : messages, dossiers connus, raccourcis, registre, droits
//! d'administrateur, langue de Windows.
//! Small Windows helpers.

use std::path::{Path, PathBuf};
use windows::core::{Interface, GUID, HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::{RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ};
use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows::Win32::UI::Shell::{IShellLinkW, IsUserAnAdmin, SHChangeNotify, SHGetKnownFolderPath, ShellExecuteExW, ShellLink, KF_FLAG_CREATE, SEE_MASK_NOCLOSEPROCESS, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK, MB_RTLREADING, MB_SETFOREGROUND, MB_YESNO, MESSAGEBOX_STYLE, SW_SHOWNORMAL};

pub fn h(s: &str) -> HSTRING {
    HSTRING::from(s)
}

pub fn hp(p: &Path) -> HSTRING {
    HSTRING::from(p.as_os_str())
}

/// Langue de Windows (parmi celles de TAMGA, sinon l'anglais).
pub fn ui_lang() -> &'static str {
    crate::lang::from_langid(unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() })
}

fn rtl(lang: &str) -> MESSAGEBOX_STYLE {
    if lang == "ar" {
        MB_RTLREADING
    } else {
        MESSAGEBOX_STYLE(0)
    }
}

pub fn error(owner: Option<HWND>, text: &str, title: &str) {
    unsafe {
        MessageBoxW(owner.unwrap_or_default(), &h(text), &h(title), MB_OK | MB_ICONERROR | MB_SETFOREGROUND | rtl(ui_lang()));
    }
}

pub fn info(owner: Option<HWND>, text: &str, title: &str, lang: &str) {
    unsafe {
        MessageBoxW(owner.unwrap_or_default(), &h(text), &h(title), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND | rtl(lang));
    }
}

pub fn ask(owner: Option<HWND>, text: &str, title: &str, lang: &str) -> bool {
    unsafe { MessageBoxW(owner.unwrap_or_default(), &h(text), &h(title), MB_YESNO | MB_ICONQUESTION | MB_SETFOREGROUND | rtl(lang)) == IDYES }
}

/// Dossier connu de Windows (Bureau, menu Démarrer…).
pub fn known_folder(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_CREATE, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

pub fn com_init() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

/// Crée un raccourci (.lnk).
pub fn shortcut(lnk: &Path, target: &Path, args: &str, workdir: &Path, icon: Option<&Path>, description: &str) -> windows::core::Result<()> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&hp(target))?;
        link.SetArguments(&h(args))?;
        link.SetWorkingDirectory(&hp(workdir))?;
        link.SetDescription(&h(description))?;
        if let Some(i) = icon {
            link.SetIconLocation(&hp(i), 0)?;
        }
        if let Some(p) = lnk.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let file: IPersistFile = link.cast()?;
        file.Save(&hp(lnk), true)
    }
}

/// « HKCU\Software\… » → (racine, sous-clé).
pub fn split_key(full: &str) -> (HKEY, String) {
    let (root, sub) = full.split_once('\\').unwrap_or((full, ""));
    let r = if root.eq_ignore_ascii_case("HKLM") { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    (r, sub.to_string())
}

/// Écrit des valeurs dans une clé (créée au besoin). Valeur : texte ou nombre.
pub enum Val<'a> {
    Str(&'a str),
    Dword(u32),
}

pub fn reg_set(full_key: &str, values: &[(&str, Val)]) -> Result<(), String> {
    let (root, sub) = split_key(full_key);
    unsafe {
        let mut k = HKEY::default();
        let r = RegCreateKeyExW(root, &h(&sub), 0, PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut k, None);
        if r.is_err() {
            return Err(format!("{full_key} : {r:?}"));
        }
        for (name, v) in values {
            let res = match v {
                Val::Str(s) => {
                    let w: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
                    let bytes = std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2);
                    RegSetValueExW(k, &h(name), 0, REG_SZ, Some(bytes))
                }
                Val::Dword(d) => RegSetValueExW(k, &h(name), 0, REG_DWORD, Some(&d.to_le_bytes())),
            };
            if res.is_err() {
                let _ = RegCloseKey(k);
                return Err(format!("{full_key}\\{name} : {res:?}"));
            }
        }
        let _ = RegCloseKey(k);
    }
    Ok(())
}

/// Supprime une clé et tout son contenu.
pub fn reg_delete(full_key: &str) {
    let (root, sub) = split_key(full_key);
    if sub.is_empty() {
        return;
    }
    unsafe {
        let _ = RegDeleteTreeW(root, &h(&sub));
    }
}

/// Lit une valeur texte (None si absente).
pub fn reg_get(full_key: &str, name: &str) -> Option<String> {
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_SZ};
    let (root, sub) = split_key(full_key);
    unsafe {
        let mut size: u32 = 0;
        if RegGetValueW(root, &h(&sub), &h(name), RRF_RT_REG_SZ, None, None, Some(&mut size)).is_err() || size == 0 {
            return None;
        }
        let mut buf = vec![0u16; size as usize / 2 + 1];
        if RegGetValueW(root, &h(&sub), &h(name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)).is_err() {
            return None;
        }
        let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..n]))
    }
}

pub fn notify_assoc() {
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

pub fn is_admin() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}

/// Relance un programme avec les droits d'administrateur (fenêtre de Windows « Voulez-vous
/// autoriser… ») et attend la fin. None : refusé par l'utilisateur.
pub fn run_elevated(exe: &Path, args: &str, owner: Option<HWND>) -> Option<u32> {
    unsafe {
        let verb = h("runas");
        let file = hp(exe);
        let params = h(args);
        let mut sei = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            hwnd: owner.unwrap_or_default(),
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(params.as_ptr()),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        ShellExecuteExW(&mut sei).ok()?;
        if sei.hProcess.is_invalid() {
            return Some(0);
        }
        WaitForSingleObject(sei.hProcess, INFINITE);
        let mut code = 0u32;
        let _ = GetExitCodeProcess(sei.hProcess, &mut code);
        let _ = CloseHandle(sei.hProcess);
        Some(code)
    }
}

/// Ligne de commande d'arguments.
pub fn join_args(args: &[String]) -> String {
    args.iter().map(|a| crate::logic::quote(a)).collect::<Vec<_>>().join(" ")
}
