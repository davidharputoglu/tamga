// Icône, manifeste Windows (styles visuels, DPI, pas d'élévation automatique) et
// informations de version du programme d'installation.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("res/stub.rc", embed_resource::NONE).manifest_optional().unwrap();
    }
    println!("cargo:rerun-if-changed=res/stub.rc");
    println!("cargo:rerun-if-changed=res/stub.manifest");
    println!("cargo:rerun-if-changed=res/tamga.ico");
}
