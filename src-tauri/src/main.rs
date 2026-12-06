// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // « tamga convert fichier.deb --to rpm » : mode texte, sans ouvrir de fenêtre.
    if let Some(code) = tamga_lib::run_cli_if_requested() {
        std::process::exit(code);
    }
    #[cfg(target_os = "linux")]
    display_workarounds();
    tamga_lib::run();
}

/// Fenêtre vide sur certains ordinateurs : avec une carte NVIDIA, sous Wayland ou dans une
/// machine virtuelle, le moteur d'affichage (WebKitGTK) n'arrive pas à dessiner l'interface
/// avec l'accélération graphique « DMA-BUF ». Sans elle, TAMGA s'affiche partout ; l'interface
/// est simple, la différence ne se voit pas. Une variable déjà donnée par la personne est gardée.
#[cfg(target_os = "linux")]
fn display_workarounds() {
    // Appelé au tout début, avant le moindre fil d'exécution : set_var est sûr ici.
    let set_default = |name: &str| {
        if std::env::var_os(name).is_none() {
            unsafe { std::env::set_var(name, "1") };
        }
    };
    set_default("WEBKIT_DISABLE_DMABUF_RENDERER");
    // Machine virtuelle (VirtualBox, VMware, QEMU/KVM, Hyper-V, Parallels…) : pas de vraie carte
    // graphique, l'affichage composé de WebKit y donne souvent une fenêtre vide.
    if in_virtual_machine() {
        set_default("WEBKIT_DISABLE_COMPOSITING_MODE");
    }
}

#[cfg(target_os = "linux")]
fn in_virtual_machine() -> bool {
    const SIGNS: [&str; 8] = ["virtualbox", "vmware", "qemu", "kvm", "virtual machine", "parallels", "bochs", "xen"];
    ["sys_vendor", "product_name", "board_vendor"].iter().any(|f| {
        std::fs::read_to_string(format!("/sys/class/dmi/id/{f}"))
            .map(|v| {
                let v = v.to_lowercase();
                SIGNS.iter().any(|s| v.contains(s))
            })
            .unwrap_or(false)
    })
}
