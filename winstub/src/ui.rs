//! Assistant d'installation (fenêtres Windows natives) : langue, bienvenue, licence, type
//! d'installation, options personnalisées, progression, fin.
//! Native Win32 setup wizard.

use crate::lang::{native_name, t};
use crate::logic::{self, Choices, Record};
use crate::setup;
use crate::win::{self, h};
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tamga_sfx::{Footer, Manifest};
use windows::core::{w, PCWSTR, PWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, GetSysColorBrush, SetBkMode, COLOR_WINDOW, HDC, HFONT, TRANSPARENT};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{InitCommonControlsEx, ICC_PROGRESS_CLASS, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, PBM_SETPOS, PBM_SETRANGE32};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::Shell::{SHBrowseForFolderW, SHGetPathFromIDListW, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS, BROWSEINFOW};
use windows::Win32::UI::WindowsAndMessaging::*;

const ID_BACK: i32 = 1001;
const ID_NEXT: i32 = 1002;
const ID_CANCEL: i32 = 1003;
const ID_BROWSE: i32 = 1004;
const ID_TYPE_STD: i32 = 1010;
const ID_TYPE_CUSTOM: i32 = 1011;
const ID_ACCEPT: i32 = 1012;
const ID_REFUSE: i32 = 1013;
const ID_FOR_ME: i32 = 1014;
const ID_FOR_ALL: i32 = 1015;
const ID_LANG_OK: i32 = 1100;
const ID_LANG_CANCEL: i32 = 1101;
const WM_PROGRESS: u32 = WM_APP + 1;
const WM_DONE: u32 = WM_APP + 2;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Welcome,
    License,
    Kind,
    Custom,
    Progress,
    Finish,
}

/// Texte de progression et résultat, échangés avec le fil d'installation.
static STATUS: Mutex<String> = Mutex::new(String::new());
static RESULT: Mutex<Option<Result<Record, String>>> = Mutex::new(None);

struct App {
    hwnd: HWND,
    exe: PathBuf,
    footer: Footer,
    man: Manifest,
    c: Choices,
    lang: String,
    page: Page,
    elevated: bool,
    custom: bool,
    accepted: bool,
    exit_code: i32,
    // En-tête et boutons
    title: HWND,
    subtitle: HWND,
    back: HWND,
    next: HWND,
    cancel: HWND,
    // Pages
    welcome_text: HWND,
    license_edit: HWND,
    accept: HWND,
    refuse: HWND,
    type_std: HWND,
    type_std_desc: HWND,
    type_custom: HWND,
    type_custom_desc: HWND,
    folder_label: HWND,
    folder_edit: HWND,
    browse: HWND,
    for_me: HWND,
    for_all: HWND,
    comp_label: HWND,
    comps: Vec<(String, HWND)>,
    desktop: HWND,
    startmenu: HWND,
    assoc: HWND,
    space: HWND,
    status: HWND,
    bar: HWND,
    finish_text: HWND,
    launch: HWND,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static LANG_RESULT: RefCell<Option<Option<String>>> = const { RefCell::new(None) };
}

fn s(v: i32, scale: f32) -> i32 {
    (v as f32 * scale).round() as i32
}

fn scale() -> f32 {
    let dpi = unsafe { GetDpiForSystem() };
    if dpi == 0 {
        1.0
    } else {
        dpi as f32 / 96.0
    }
}

fn hinstance() -> HINSTANCE {
    unsafe { GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default() }
}

fn fonts() -> (HFONT, HFONT) {
    unsafe {
        let mut ncm = NONCLIENTMETRICSW { cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
        let _ = SystemParametersInfoW(SPI_GETNONCLIENTMETRICS, ncm.cbSize, Some(&mut ncm as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let normal = CreateFontIndirectW(&ncm.lfMessageFont);
        let mut b = ncm.lfMessageFont;
        b.lfWeight = 700;
        b.lfHeight = (b.lfHeight as f32 * 1.35) as i32;
        let bold = CreateFontIndirectW(&b);
        (normal, bold)
    }
}

fn set_text(hwnd: HWND, text: &str) {
    unsafe {
        let _ = SetWindowTextW(hwnd, &h(&text.replace("\r\n", "\n").replace('\n', "\r\n")));
    }
}

fn get_text(hwnd: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(hwnd);
        let mut buf = vec![0u16; n as usize + 1];
        let got = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..got as usize])
    }
}

fn checked(hwnd: HWND) -> bool {
    unsafe { SendMessageW(hwnd, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1 }
}

fn set_check(hwnd: HWND, on: bool) {
    unsafe {
        SendMessageW(hwnd, BM_SETCHECK, WPARAM(on as usize), LPARAM(0));
    }
}

fn show(hwnd: HWND, on: bool) {
    unsafe {
        let _ = ShowWindow(hwnd, if on { SW_SHOW } else { SW_HIDE });
    }
}

fn enable(hwnd: HWND, on: bool) {
    unsafe {
        let _ = EnableWindow(hwnd, on);
    }
}

/// Crée un contrôle enfant (coordonnées en pixels « 96 ppp », mises à l'échelle).
#[allow(clippy::too_many_arguments)]
fn control(parent: HWND, class: PCWSTR, text: &str, style: u32, x: i32, y: i32, w: i32, hgt: i32, id: i32, font: HFONT, sc: f32) -> HWND {
    unsafe {
        let ex = if class == w!("EDIT") { WS_EX_CLIENTEDGE } else { WINDOW_EX_STYLE(0) };
        let hwnd = CreateWindowExW(
            ex,
            class,
            &h(text),
            WINDOW_STYLE(style) | WS_CHILD | WS_VISIBLE,
            s(x, sc),
            s(y, sc),
            s(w, sc),
            s(hgt, sc),
            parent,
            HMENU(id as usize as *mut _),
            hinstance(),
            None,
        )
        .unwrap_or_default();
        SendMessageW(hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        hwnd
    }
}

const BS_PUSH: u32 = 0x0000_0000 | 0x0001_0000; // BS_PUSHBUTTON | WS_TABSTOP
const BS_DEFPUSH: u32 = 0x0000_0001 | 0x0001_0000;
const BS_CHECK: u32 = 0x0000_0003 | 0x0001_0000; // BS_AUTOCHECKBOX
const BS_RADIO: u32 = 0x0000_0009 | 0x0001_0000; // BS_AUTORADIOBUTTON
const BS_MULTI: u32 = 0x0000_2000; // BS_MULTILINE
const GROUP: u32 = 0x0002_0000; // WS_GROUP
const SS_LEFT: u32 = 0;
const SS_ETCHED: u32 = 0x0000_0010; // SS_ETCHEDHORZ
const ES_AUTOH: u32 = 0x0080 | 0x0001_0000; // ES_AUTOHSCROLL | WS_TABSTOP
const ES_READ_MULTI: u32 = 0x0004 | 0x0800 | 0x0040 | 0x0020_0000 | 0x0001_0000; // MULTILINE|READONLY|AUTOVSCROLL|WS_VSCROLL|TABSTOP

// ------------------------------------------------------------------ choix dans une liste (menu de TamgaPort)

const ID_PICK_LIST: i32 = 1300;
const ID_PICK_OK: i32 = 1301;
const ID_PICK_CANCEL: i32 = 1302;

thread_local! {
    static PICK_RESULT: RefCell<Option<Option<usize>>> = const { RefCell::new(None) };
}

/// Fenêtre avec une liste : retourne l'élément choisi (double-clic ou bouton), None : fermé.
pub fn pick(title: &str, prompt: &str, items: &[String], ok: &str, cancel: &str) -> Option<usize> {
    unsafe {
        init_controls();
        let sc = scale();
        let (font, _) = fonts();
        let class = w!("TamgaPortMenu");
        let icon = LoadIconW(hinstance(), w!("MAINICON")).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(pick_proc),
            hInstance: hinstance(),
            hIcon: icon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let (ww, wh) = window_size(420, 360, sc);
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, &h(title), WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, CW_USEDEFAULT, CW_USEDEFAULT, ww, wh, None, None, hinstance(), None).ok()?;
        center(hwnd);
        control(hwnd, w!("STATIC"), prompt, SS_LEFT, 20, 16, 380, 20, 0, font, sc);
        // LBS_NOTIFY | WS_VSCROLL | WS_BORDER | WS_TABSTOP | LBS_NOINTEGRALHEIGHT
        let list = control(hwnd, w!("LISTBOX"), "", 0x0001 | 0x0020_0000 | 0x0080_0000 | 0x0001_0000 | 0x0100, 20, 42, 380, 262, ID_PICK_LIST, font, sc);
        for it in items {
            SendMessageW(list, LB_ADDSTRING, WPARAM(0), LPARAM(h(it).as_ptr() as isize));
        }
        SendMessageW(list, LB_SETCURSEL, WPARAM(0), LPARAM(0));
        control(hwnd, w!("BUTTON"), ok, BS_DEFPUSH, 200, 318, 96, 28, ID_PICK_OK, font, sc);
        control(hwnd, w!("BUTTON"), cancel, BS_PUSH, 304, 318, 96, 28, ID_PICK_CANCEL, font, sc);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        SetFocus(list).ok();
        PICK_RESULT.with(|r| *r.borrow_mut() = None);
        let mut msg = MSG::default();
        loop {
            if PICK_RESULT.with(|r| r.borrow().is_some()) {
                break;
            }
            if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
                break;
            }
            if !IsDialogMessageW(hwnd, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let chosen = PICK_RESULT.with(|r| r.borrow_mut().take()).flatten();
        let _ = DestroyWindow(hwnd);
        chosen
    }
}

unsafe extern "system" fn pick_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as i32;
            let code = ((wp.0 >> 16) & 0xffff) as u32;
            let chosen = || {
                let list = GetDlgItem(hwnd, ID_PICK_LIST).unwrap_or_default();
                let i = SendMessageW(list, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
                (i >= 0).then_some(i as usize)
            };
            if id == ID_PICK_OK || id == 1 || (id == ID_PICK_LIST && code == LBN_DBLCLK) {
                if let Some(i) = chosen() {
                    PICK_RESULT.with(|r| *r.borrow_mut() = Some(Some(i)));
                }
            } else if id == ID_PICK_CANCEL || id == 2 {
                PICK_RESULT.with(|r| *r.borrow_mut() = Some(None));
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            PICK_RESULT.with(|r| *r.borrow_mut() = Some(None));
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => ctl_color(wp),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

// ------------------------------------------------------------------ choix de la langue

/// Petite fenêtre de choix de la langue. None : annulé.
pub fn choose_language(man: &Manifest, default: &str) -> Option<String> {
    let offered = man.offered_languages();
    unsafe {
        init_controls();
        let sc = scale();
        let (font, _) = fonts();
        let class = w!("TamgaSetupLang");
        let icon = LoadIconW(hinstance(), w!("MAINICON")).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(lang_proc),
            hInstance: hinstance(),
            hIcon: icon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let (ww, wh) = window_size(360, 160, sc);
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, &h(&t(default, "lang_title", &[])), WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU, CW_USEDEFAULT, CW_USEDEFAULT, ww, wh, None, None, hinstance(), None).ok()?;
        center(hwnd);
        control(hwnd, w!("STATIC"), &t(default, "lang_prompt", &[]), SS_LEFT, 20, 16, 320, 20, 0, font, sc);
        let combo = control(hwnd, w!("COMBOBOX"), "", 0x0003 | 0x0020_0000 | 0x0001_0000, 20, 42, 320, 200, 1200, font, sc); // CBS_DROPDOWNLIST|WS_VSCROLL|WS_TABSTOP
        for l in &offered {
            SendMessageW(combo, CB_ADDSTRING, WPARAM(0), LPARAM(h(native_name(l)).as_ptr() as isize));
        }
        let idx = offered.iter().position(|l| l == default).unwrap_or(0);
        SendMessageW(combo, CB_SETCURSEL, WPARAM(idx), LPARAM(0));
        control(hwnd, w!("BUTTON"), &t(default, "ok", &[]), BS_DEFPUSH, 150, 86, 90, 28, ID_LANG_OK, font, sc);
        control(hwnd, w!("BUTTON"), &t(default, "cancel", &[]), BS_PUSH, 250, 86, 90, 28, ID_LANG_CANCEL, font, sc);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        SetFocus(combo).ok();
        LANG_RESULT.with(|r| *r.borrow_mut() = None);
        let mut msg = MSG::default();
        loop {
            if LANG_RESULT.with(|r| r.borrow().is_some()) {
                break;
            }
            if !GetMessageW(&mut msg, None, 0, 0).as_bool() {
                break;
            }
            if !IsDialogMessageW(hwnd, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let chosen = LANG_RESULT.with(|r| r.borrow_mut().take()).flatten();
        let sel = chosen.and_then(|i| i.parse::<usize>().ok()).and_then(|i| offered.get(i).cloned());
        let _ = DestroyWindow(hwnd);
        sel
    }
}

unsafe extern "system" fn lang_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as i32;
            if id == ID_LANG_OK || id == 1 {
                let combo = GetDlgItem(hwnd, 1200).unwrap_or_default();
                let i = SendMessageW(combo, CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
                LANG_RESULT.with(|r| *r.borrow_mut() = Some(Some(i.to_string())));
            } else if id == ID_LANG_CANCEL || id == 2 {
                LANG_RESULT.with(|r| *r.borrow_mut() = Some(None));
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            LANG_RESULT.with(|r| *r.borrow_mut() = Some(None));
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => ctl_color(wp),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn ctl_color(wp: WPARAM) -> LRESULT {
    let hdc = HDC(wp.0 as *mut _);
    SetBkMode(hdc, TRANSPARENT);
    LRESULT(GetSysColorBrush(COLOR_WINDOW).0 as isize)
}

fn init_controls() {
    unsafe {
        let icc = INITCOMMONCONTROLSEX { dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_PROGRESS_CLASS | ICC_STANDARD_CLASSES };
        let _ = InitCommonControlsEx(&icc);
    }
}

/// Taille de fenêtre pour une zone intérieure donnée.
fn window_size(cw: i32, ch: i32, sc: f32) -> (i32, i32) {
    let mut r = RECT { left: 0, top: 0, right: s(cw, sc), bottom: s(ch, sc) };
    unsafe {
        let _ = AdjustWindowRectEx(&mut r, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU, false, WINDOW_EX_STYLE(0));
    }
    (r.right - r.left, r.bottom - r.top)
}

fn center(hwnd: HWND) {
    unsafe {
        let mut r = RECT::default();
        let _ = GetWindowRect(hwnd, &mut r);
        let (w, hh) = (r.right - r.left, r.bottom - r.top);
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let _ = SetWindowPos(hwnd, None, (sw - w) / 2, (sh - hh) / 3, 0, 0, SWP_NOSIZE | SWP_NOZORDER);
    }
}

// ------------------------------------------------------------------ assistant

/// Ouvre l'assistant. Retourne le code de sortie du programme.
pub fn wizard(exe: &Path, footer: &Footer, man: &Manifest, c: Choices, elevated: bool) -> i32 {
    unsafe {
        init_controls();
        win::com_init();
        let sc = scale();
        let (font, bold) = fonts();
        let lang = c.lang.clone();
        let class = w!("TamgaSetupWizard");
        let icon = LoadIconW(hinstance(), w!("MAINICON")).unwrap_or_default();
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wizard_proc),
            hInstance: hinstance(),
            hIcon: icon,
            hIconSm: icon,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: class,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let (ww, wh) = window_size(560, 410, sc);
        // L'arabe s'écrit de droite à gauche : toute la fenêtre est retournée.
        let ex = if lang == "ar" { WS_EX_LAYOUTRTL } else { WINDOW_EX_STYLE(0) };
        let title = t(&lang, "welcome_h", &[("name", &man.name)]);
        let Ok(hwnd) = CreateWindowExW(ex, class, &h(&title), WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, CW_USEDEFAULT, CW_USEDEFAULT, ww, wh, None, None, hinstance(), None) else {
            return 1;
        };
        center(hwnd);

        let n = |k: &str| t(&lang, k, &[("name", &man.name), ("version", &man.version)]);
        let st = w!("STATIC");
        let bt = w!("BUTTON");
        // En-tête : titre, sous-titre, icône, séparateur.
        let title_h = control(hwnd, st, "", SS_LEFT, 20, 12, 470, 24, 0, bold, sc);
        let subtitle = control(hwnd, st, "", SS_LEFT, 32, 40, 458, 18, 0, font, sc);
        let ico = control(hwnd, st, "", 0x0003, 500, 14, 40, 40, 0, font, sc); // SS_ICON
        let big = LoadImageW(hinstance(), w!("MAINICON"), IMAGE_ICON, s(40, sc), s(40, sc), LR_DEFAULTCOLOR).map(|h| HICON(h.0)).unwrap_or(icon);
        SendMessageW(ico, STM_SETICON, WPARAM(big.0 as usize), LPARAM(0));
        control(hwnd, st, "", SS_ETCHED, 0, 66, 560, 2, 0, font, sc);
        control(hwnd, st, "", SS_ETCHED, 0, 360, 560, 2, 0, font, sc);
        let back = control(hwnd, bt, &n("back"), BS_PUSH, 262, 372, 92, 28, ID_BACK, font, sc);
        let next = control(hwnd, bt, &n("next"), BS_DEFPUSH, 358, 372, 92, 28, ID_NEXT, font, sc);
        let cancel = control(hwnd, bt, &n("cancel"), BS_PUSH, 458, 372, 92, 28, ID_CANCEL, font, sc);

        // Pages.
        let welcome_text = control(hwnd, st, &n("welcome_text"), SS_LEFT, 28, 88, 504, 250, 0, font, sc);
        let lic = Manifest::pick(&man.license, &lang).unwrap_or("").to_string();
        let license_edit = control(hwnd, w!("EDIT"), "", ES_READ_MULTI, 24, 80, 512, 210, 0, font, sc);
        set_text(license_edit, &lic);
        let accept = control(hwnd, bt, &n("license_accept"), BS_RADIO | GROUP, 24, 298, 512, 22, ID_ACCEPT, font, sc);
        let refuse = control(hwnd, bt, &n("license_refuse"), BS_RADIO, 24, 322, 512, 22, ID_REFUSE, font, sc);
        set_check(refuse, true);
        let type_std = control(hwnd, bt, &n("type_standard"), BS_RADIO | GROUP, 24, 90, 512, 24, ID_TYPE_STD, bold, sc);
        let type_std_desc = control(hwnd, st, &n("type_standard_desc"), SS_LEFT, 46, 116, 490, 44, 0, font, sc);
        let type_custom = control(hwnd, bt, &n("type_custom"), BS_RADIO, 24, 180, 512, 24, ID_TYPE_CUSTOM, bold, sc);
        let type_custom_desc = control(hwnd, st, &n("type_custom_desc"), SS_LEFT, 46, 206, 490, 44, 0, font, sc);
        set_check(type_std, true);

        let mut y = 80;
        let folder_label = control(hwnd, st, &n("folder"), SS_LEFT, 24, y, 512, 18, 0, font, sc);
        y += 20;
        let folder_edit = control(hwnd, w!("EDIT"), &c.dir.to_string_lossy(), ES_AUTOH, 24, y, 412, 24, 0, font, sc);
        let browse = control(hwnd, bt, &n("browse"), BS_PUSH, 444, y - 1, 92, 26, ID_BROWSE, font, sc);
        y += 32;
        let for_me = control(hwnd, bt, &n("for_me"), BS_RADIO | GROUP, 24, y, 512, 20, ID_FOR_ME, font, sc);
        y += 22;
        let for_all = control(hwnd, bt, &n("for_all"), BS_RADIO, 24, y, 512, 20, ID_FOR_ALL, font, sc);
        set_check(if c.all_users { for_all } else { for_me }, true);
        y += 28;
        let shown_comps: Vec<&tamga_sfx::Component> = man.components.iter().filter(|c| !c.required).collect();
        let comp_label = control(hwnd, st, &n("components"), SS_LEFT, 24, y, 512, 18, 0, font, sc);
        let mut comps = Vec::new();
        if !shown_comps.is_empty() {
            y += 20;
            for (i, comp) in shown_comps.iter().enumerate() {
                let label = Manifest::pick(&comp.names, &lang).unwrap_or(&comp.id).to_string();
                let x = if i % 2 == 0 { 34 } else { 290 };
                let cb = control(hwnd, bt, &label, BS_CHECK | if i == 0 { GROUP } else { 0 }, x, y, 246, 20, 1300 + i as i32, font, sc);
                set_check(cb, c.components.iter().any(|x| *x == comp.id));
                comps.push((comp.id.clone(), cb));
                if i % 2 == 1 {
                    y += 22;
                }
            }
            if shown_comps.len() % 2 == 1 {
                y += 22;
            }
            y += 4;
        }
        let desktop = control(hwnd, bt, &n("desktop"), BS_CHECK | GROUP, 24, y, 512, 20, 1400, font, sc);
        set_check(desktop, c.desktop);
        y += 22;
        let startmenu = control(hwnd, bt, &n("startmenu"), BS_CHECK, 24, y, 512, 20, 1401, font, sc);
        set_check(startmenu, c.start_menu);
        y += 22;
        let exts = man.associations.iter().map(|a| a.ext.clone()).collect::<Vec<_>>().join(", ");
        let assoc = control(hwnd, bt, &t(&lang, "assoc", &[("name", &man.name), ("exts", &exts)]), BS_CHECK, 24, y, 512, 20, 1402, font, sc);
        set_check(assoc, c.assoc);
        let space = control(hwnd, st, &t(&lang, "space", &[("size", &logic::fmt_size(man.installed_size))]), SS_LEFT, 24, 334, 512, 18, 0, font, sc);

        let status = control(hwnd, st, "", SS_LEFT | 0x0000_4000, 24, 120, 512, 20, 0, font, sc); // SS_PATHELLIPSIS
        let bar = control(hwnd, w!("msctls_progress32"), "", 0, 24, 146, 512, 22, 0, font, sc);
        SendMessageW(bar, PBM_SETRANGE32, WPARAM(0), LPARAM(1000));
        let finish_text = control(hwnd, st, "", SS_LEFT, 28, 88, 504, 180, 0, font, sc);
        let launch = control(hwnd, bt, &n("finish_launch"), BS_CHECK | BS_MULTI, 28, 290, 504, 22, 1500, font, sc);
        set_check(launch, true);

        let app = App {
            hwnd,
            exe: exe.to_path_buf(),
            footer: *footer,
            man: man.clone(),
            c,
            lang,
            page: Page::Welcome,
            elevated,
            custom: false,
            accepted: false,
            exit_code: 3,
            title: title_h,
            subtitle,
            back,
            next,
            cancel,
            welcome_text,
            license_edit,
            accept,
            refuse,
            type_std,
            type_std_desc,
            type_custom,
            type_custom_desc,
            folder_label,
            folder_edit,
            browse,
            for_me,
            for_all,
            comp_label,
            comps,
            desktop,
            startmenu,
            assoc,
            space,
            status,
            bar,
            finish_text,
            launch,
        };
        APP.with(|a| *a.borrow_mut() = Some(app));
        if elevated {
            // Relancé en administrateur : on installe tout de suite.
            go(Page::Progress);
            start_install();
        } else {
            go(Page::Welcome);
        }
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if !IsDialogMessageW(hwnd, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        APP.with(|a| a.borrow().as_ref().map(|a| a.exit_code)).unwrap_or(1)
    }
}

fn pages(a: &App) -> Vec<Page> {
    let mut v = vec![Page::Welcome];
    if !a.man.license.is_empty() {
        v.push(Page::License);
    }
    v.push(Page::Kind);
    if a.custom {
        v.push(Page::Custom);
    }
    v
}

/// Affiche une page.
fn go(p: Page) {
    APP.with(|cell| {
        let mut b = cell.borrow_mut();
        let Some(a) = b.as_mut() else { return };
        a.page = p;
        let name = a.man.name.clone();
        let version = a.man.version.clone();
        let tt = |k: &str| t(&a.lang, k, &[("name", &name), ("version", &version)]);
        let (title, sub) = match p {
            Page::Welcome => (tt("welcome_h"), tt("welcome_sub")),
            Page::License => (tt("license_h"), tt("license_sub")),
            Page::Kind => (tt("type_h"), tt("type_sub")),
            Page::Custom => (tt("custom_h"), tt("custom_sub")),
            Page::Progress => (tt("progress_h"), tt("progress_sub")),
            Page::Finish => (tt("finish_h"), tt("finish_sub")),
        };
        set_text(a.title, &title);
        set_text(a.subtitle, &sub);
        show(a.welcome_text, p == Page::Welcome);
        for c in [a.license_edit, a.accept, a.refuse] {
            show(c, p == Page::License);
        }
        for c in [a.type_std, a.type_std_desc, a.type_custom, a.type_custom_desc] {
            show(c, p == Page::Kind);
        }
        let has_comps = !a.comps.is_empty();
        for c in [a.folder_label, a.folder_edit, a.browse, a.for_me, a.for_all, a.desktop, a.startmenu, a.space] {
            show(c, p == Page::Custom);
        }
        show(a.comp_label, p == Page::Custom && has_comps);
        for (_, c) in &a.comps {
            show(*c, p == Page::Custom);
        }
        show(a.assoc, p == Page::Custom && !a.man.associations.is_empty());
        show(a.status, p == Page::Progress);
        show(a.bar, p == Page::Progress);
        show(a.finish_text, p == Page::Finish);
        // Pas de « lancer maintenant » en administrateur (le programme tournerait avec ces droits).
        show(a.launch, p == Page::Finish && !a.elevated);
        let seq = pages(a);
        let first = seq.first().copied() == Some(p);
        let last_setup = matches!(p, Page::Custom) || (p == Page::Kind && !a.custom);
        enable(a.back, !first && matches!(p, Page::License | Page::Kind | Page::Custom));
        show(a.back, !matches!(p, Page::Progress | Page::Finish));
        set_text(a.next, &tt(if p == Page::Finish { "finish" } else if last_setup { "install" } else { "next" }));
        enable(a.next, match p {
            Page::License => a.accepted,
            Page::Progress => false,
            _ => true,
        });
        enable(a.cancel, !matches!(p, Page::Progress | Page::Finish));
        show(a.cancel, p != Page::Finish);
        unsafe {
            SetFocus(a.next).ok();
        }
    });
}

fn read_choices(a: &mut App) {
    if a.custom {
        a.c.dir = PathBuf::from(get_text(a.folder_edit).trim());
        a.c.all_users = checked(a.for_all);
        a.c.desktop = checked(a.desktop);
        a.c.start_menu = checked(a.startmenu);
        a.c.assoc = checked(a.assoc);
        let mut comps: Vec<String> = a.man.components.iter().filter(|c| c.required).map(|c| c.id.clone()).collect();
        for (id, hw) in &a.comps {
            if checked(*hw) {
                comps.push(id.clone());
            }
        }
        a.c.components = comps;
    }
}

fn on_next() {
    let next_page = APP.with(|cell| {
        let mut b = cell.borrow_mut();
        let a = b.as_mut()?;
        match a.page {
            Page::Finish => {
                if !a.elevated && checked(a.launch) {
                    setup::launch(&a.man, &a.c.dir);
                }
                a.exit_code = 0;
                unsafe {
                    let _ = DestroyWindow(a.hwnd);
                }
                None
            }
            Page::Kind => {
                a.custom = checked(a.type_custom);
                if a.custom {
                    Some(Page::Custom)
                } else {
                    Some(Page::Progress)
                }
            }
            Page::Custom => Some(Page::Progress),
            p => {
                let seq = pages(a);
                let i = seq.iter().position(|x| *x == p).unwrap_or(0);
                seq.get(i + 1).copied()
            }
        }
    });
    match next_page {
        Some(Page::Progress) => begin_install(),
        Some(p) => go(p),
        None => {}
    }
}

fn on_back() {
    let prev = APP.with(|cell| {
        let b = cell.borrow();
        let a = b.as_ref()?;
        let seq = pages(a);
        let i = seq.iter().position(|x| *x == a.page)?;
        if i == 0 {
            None
        } else {
            seq.get(i - 1).copied()
        }
    });
    if let Some(p) = prev {
        go(p);
    }
}

/// Vérifie les choix puis installe (en administrateur si « tous les utilisateurs »).
fn begin_install() {
    enum Then {
        Stay,
        Elevate(PathBuf, String, HWND, String),
        Install,
    }
    let then = APP.with(|cell| {
        let mut b = cell.borrow_mut();
        let Some(a) = b.as_mut() else { return Then::Stay };
        read_choices(a);
        if a.c.dir.as_os_str().is_empty() || !a.c.dir.is_absolute() {
            win::error(Some(a.hwnd), &t(&a.lang, "error_folder", &[]), &a.man.name);
            return Then::Stay;
        }
        if a.c.all_users && !win::is_admin() {
            let mut args = a.c.to_args();
            args.insert(0, "/ELEVATED".into());
            return Then::Elevate(a.exe.clone(), win::join_args(&args), a.hwnd, a.man.name.clone());
        }
        Then::Install
    });
    match then {
        Then::Stay => {}
        Then::Install => {
            go(Page::Progress);
            start_install();
        }
        Then::Elevate(exe, args, hwnd, _name) => unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
            match win::run_elevated(&exe, &args, Some(hwnd)) {
                Some(code) => {
                    APP.with(|cell| {
                        if let Some(a) = cell.borrow_mut().as_mut() {
                            a.exit_code = code as i32;
                        }
                    });
                    let _ = DestroyWindow(hwnd);
                }
                None => {
                    // Refusé : on revient à l'assistant.
                    let _ = ShowWindow(hwnd, SW_SHOW);
                }
            }
        },
    }
}

fn start_install() {
    let job = APP.with(|cell| {
        let b = cell.borrow();
        let a = b.as_ref()?;
        Some((a.hwnd.0 as isize, a.exe.clone(), a.footer, a.man.clone(), a.c.clone()))
    });
    let Some((hwnd_raw, exe, footer, man, c)) = job else { return };
    *RESULT.lock().unwrap() = None;
    std::thread::spawn(move || {
        win::com_init();
        let hwnd = HWND(hwnd_raw as *mut _);
        let lang = c.lang.clone();
        let mut last = 0usize;
        let r = setup::install(&exe, &footer, &man, &c, &mut |done, total, file| {
            let text = match file {
                ":shortcuts" => t(&lang, "progress_shortcuts", &[]),
                ":registry" => t(&lang, "progress_registry", &[]),
                "" => String::new(),
                f => t(&lang, "progress_copy", &[("file", f)]),
            };
            let permille = if total == 0 { 1000 } else { (done * 1000 / total) as usize };
            if permille != last || file.starts_with(':') {
                last = permille;
                *STATUS.lock().unwrap() = text;
                unsafe {
                    let _ = PostMessageW(hwnd, WM_PROGRESS, WPARAM(permille), LPARAM(0));
                }
            }
        });
        *RESULT.lock().unwrap() = Some(r);
        unsafe {
            let _ = PostMessageW(hwnd, WM_DONE, WPARAM(0), LPARAM(0));
        }
    });
}

fn on_done() {
    let r = RESULT.lock().unwrap().take();
    let failed = APP.with(|cell| {
        let mut b = cell.borrow_mut();
        let a = b.as_mut()?;
        match r {
            Some(Ok(_)) => {
                let text = t(&a.lang, "finish_text", &[("name", &a.man.name)]);
                set_text(a.finish_text, &text);
                a.exit_code = 0;
                None
            }
            Some(Err(e)) => Some((a.hwnd, t(&a.lang, "error_install", &[("error", &e)]), t(&a.lang, "error_title", &[]))),
            None => None,
        }
    });
    if let Some((hwnd, text, title)) = failed {
        win::error(Some(hwnd), &text, &title);
        APP.with(|cell| {
            if let Some(a) = cell.borrow_mut().as_mut() {
                a.exit_code = 1;
            }
        });
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
        return;
    }
    go(Page::Finish);
}

fn on_cancel() -> bool {
    APP.with(|cell| {
        let b = cell.borrow();
        let Some(a) = b.as_ref() else { return true };
        if matches!(a.page, Page::Progress) {
            return false;
        }
        if a.page == Page::Finish {
            return true;
        }
        win::ask(Some(a.hwnd), &t(&a.lang, "cancel_confirm", &[("name", &a.man.name)]), &a.man.name, &a.lang)
    })
}

fn browse() {
    APP.with(|cell| {
        let b = cell.borrow();
        let Some(a) = b.as_ref() else { return };
        unsafe {
            let mut name = [0u16; 260];
            let title = h(&t(&a.lang, "folder", &[]));
            let bi = BROWSEINFOW {
                hwndOwner: a.hwnd,
                pszDisplayName: PWSTR(name.as_mut_ptr()),
                lpszTitle: PCWSTR(title.as_ptr()),
                ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE,
                ..Default::default()
            };
            let pidl = SHBrowseForFolderW(&bi);
            if pidl.is_null() {
                return;
            }
            let mut path = [0u16; 260];
            if SHGetPathFromIDListW(pidl, &mut path).as_bool() {
                let n = path.iter().position(|&c| c == 0).unwrap_or(path.len());
                let chosen = PathBuf::from(String::from_utf16_lossy(&path[..n]));
                // On ajoute le nom du programme, comme le font les installateurs habituels.
                let folder = logic::folder_name(&a.man.name);
                let full = if chosen.file_name().map(|f| f.to_string_lossy() == folder).unwrap_or(false) { chosen } else { chosen.join(folder) };
                set_text(a.folder_edit, &full.to_string_lossy());
            }
            CoTaskMemFree(Some(pidl as *const _));
        }
    });
}

/// « Pour tous les utilisateurs » : le dossier par défaut passe dans Program Files.
fn on_scope(all: bool) {
    APP.with(|cell| {
        let b = cell.borrow();
        let Some(a) = b.as_ref() else { return };
        let current = PathBuf::from(get_text(a.folder_edit).trim());
        let (user, pf) = setup::program_dirs();
        let folder = logic::folder_name(&a.man.name);
        let (from, to) = if all { (user.join(&folder), pf.join(&folder)) } else { (pf.join(&folder), user.join(&folder)) };
        if current == from {
            set_text(a.folder_edit, &to.to_string_lossy());
        }
    });
}

unsafe extern "system" fn wizard_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wp.0 & 0xffff) as i32;
            match id {
                ID_NEXT | 1 => on_next(),
                ID_BACK => on_back(),
                ID_CANCEL | 2 => {
                    if on_cancel() {
                        let _ = DestroyWindow(hwnd);
                    }
                }
                ID_BROWSE => browse(),
                ID_ACCEPT | ID_REFUSE => {
                    APP.with(|cell| {
                        if let Some(a) = cell.borrow_mut().as_mut() {
                            a.accepted = checked(a.accept);
                            enable(a.next, a.accepted);
                        }
                    });
                }
                ID_TYPE_STD | ID_TYPE_CUSTOM => {
                    APP.with(|cell| {
                        if let Some(a) = cell.borrow_mut().as_mut() {
                            a.custom = checked(a.type_custom);
                            let key = if a.custom { "next" } else { "install" };
                            set_text(a.next, &t(&a.lang, key, &[]));
                        }
                    });
                }
                ID_FOR_ME => on_scope(false),
                ID_FOR_ALL => on_scope(true),
                _ => {}
            }
            LRESULT(0)
        }
        WM_PROGRESS => {
            APP.with(|cell| {
                if let Some(a) = cell.borrow().as_ref() {
                    SendMessageW(a.bar, PBM_SETPOS, WPARAM(wp.0), LPARAM(0));
                    let s = STATUS.lock().unwrap().clone();
                    set_text(a.status, &s);
                }
            });
            LRESULT(0)
        }
        WM_DONE => {
            on_done();
            LRESULT(0)
        }
        WM_CLOSE => {
            if on_cancel() {
                let _ = DestroyWindow(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => ctl_color(wp),
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
