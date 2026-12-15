//! Programme de test de TamgaPort : compte ses lancements, dans le registre (HKCU) et dans un
//! fichier de %APPDATA%, comme les réglages d'un vrai programme.
//! TamgaPort test program: counts its runs in the registry and in %APPDATA%.

use std::process::Command;

const KEY: &str = r"HKCU\Software\TamgaTest Compteur";

fn main() {
    let out = Command::new("reg").args(["query", KEY, "/v", "Compte"]).output().ok();
    let before = out
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout).lines().find_map(|l| {
                let l = l.trim();
                let rest = l.strip_prefix("Compte")?.trim().strip_prefix("REG_DWORD")?.trim();
                u32::from_str_radix(rest.trim_start_matches("0x"), 16).ok()
            })
        })
        .unwrap_or(0);
    let n = before + 1;
    let ok = Command::new("reg").args(["add", KEY, "/v", "Compte", "/t", "REG_DWORD", "/d", &n.to_string(), "/f"]).status().map(|s| s.success()).unwrap_or(false);
    let dir = std::path::Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("TamgaTest Compteur");
    std::fs::create_dir_all(&dir).expect("APPDATA");
    std::fs::write(dir.join("compte.txt"), n.to_string()).expect("compte.txt");
    println!("{n}");
    std::process::exit(if ok { 0 } else { 1 });
}
