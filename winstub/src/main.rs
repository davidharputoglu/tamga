//! Programme d'installation de TAMGA pour Windows : selon la description placée à la fin
//! du fichier, il installe (setup.exe), désinstalle (uninstall.exe) ou lance un programme
//! portable sans l'installer.
//! TAMGA's Windows setup / uninstaller / portable launcher.
#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod lang;
mod logic;
#[cfg(windows)]
mod port;
#[cfg(windows)]
mod portable;
mod portrun;
#[cfg(windows)]
mod setup;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod uninstall;
#[cfg(windows)]
mod win;

#[cfg(windows)]
fn main() {
    std::process::exit(run());
}

#[cfg(windows)]
fn run() -> i32 {
    let exe = std::env::current_exe().unwrap_or_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = logic::parse_opts(&args);
    let read = std::fs::File::open(&exe).ok().and_then(|mut f| tamga_sfx::Footer::read(&mut f).ok().flatten());
    let Some((footer, man)) = read else {
        let l = win::ui_lang();
        win::error(None, &lang::t(l, "error_damaged", &[]), "TAMGA");
        return 2;
    };
    match man.kind.unwrap_or(tamga_sfx::Kind::Setup) {
        tamga_sfx::Kind::Setup => setup::run(&exe, &footer, &man, &opts),
        tamga_sfx::Kind::Portable => portable::run(&exe, &footer, &man, &opts),
        tamga_sfx::Kind::Uninstall => uninstall::run(&exe, &man, &opts),
        tamga_sfx::Kind::Port => port::run(&exe, &args),
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Ce programme ne fonctionne que sous Windows / Windows only.");
    std::process::exit(1);
}
