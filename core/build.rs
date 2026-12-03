// Programme d'installation Windows (winstub) intégré à TAMGA : celui indiqué par la variable
// TAMGA_WINSTUB, sinon celui compilé dans ../winstub. Sans lui, TAMGA ne propose pas les
// installateurs Windows (setup.exe, version portable).
use std::path::PathBuf;

fn main() {
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("winstub.exe");
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let candidates: Vec<PathBuf> = std::env::var_os("TAMGA_WINSTUB")
        .map(PathBuf::from)
        .into_iter()
        .chain([manifest.join("../winstub/target/x86_64-pc-windows-gnu/release/tamga-winstub.exe"), manifest.join("../winstub/target/x86_64-pc-windows-msvc/release/tamga-winstub.exe"), manifest.join("../winstub/target/release/tamga-winstub.exe")])
        .collect();
    let found = candidates.iter().find(|p| p.is_file());
    match found {
        Some(p) => {
            std::fs::copy(p, &out).unwrap();
            let _ = p;
        }
        None => std::fs::write(&out, b"").unwrap(),
    }
    println!("cargo:rerun-if-env-changed=TAMGA_WINSTUB");
    for c in &candidates {
        println!("cargo:rerun-if-changed={}", c.display());
    }
}
