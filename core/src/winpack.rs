//! Installateurs Windows (setup.exe) et programmes portables (.exe) : le programme
//! d'installation de TAMGA (winstub), avec l'icône et le nom du programme, suivi des
//! fichiers (archive .zip), de la description (JSON) et d'un pied qui dit où les trouver.
//! Windows setup.exe / portable .exe builder.

use anyhow::{bail, Context, Result};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
pub use tamga_sfx::{Association, Component, Kind, Launch, Manifest};

/// Programme d'installation Windows intégré au moment de la compilation (vide s'il manque).
static STUB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/winstub.exe"));

/// TAMGA sait-il fabriquer des installateurs Windows ?
pub fn available() -> bool {
    STUB.len() > 1024
}

/// Contenu d'un fichier à mettre dans l'installateur.
pub enum Source {
    Bytes(Vec<u8>),
    File(PathBuf),
}

/// Lanceur avec l'icône et les informations du programme (visibles dans l'Explorateur et dans
/// la fenêtre « Voulez-vous autoriser… » de Windows).
fn stub_for(man: &Manifest, icon_ico: Option<&[u8]>) -> Result<Vec<u8>> {
    if !available() {
        bail!("err.win_unavailable");
    }
    let mut image = editpe::Image::parse(STUB).map_err(|e| anyhow::anyhow!("lanceur Windows illisible : {e}"))?;
    let mut res = image.resource_directory().cloned().unwrap_or_default();
    if let Some(ico) = icon_ico {
        res.set_main_icon(ico).map_err(|e| anyhow::anyhow!("icône : {e}"))?;
    }
    if let Ok(Some(mut vi)) = res.get_version_info() {
        let what = match man.kind {
            Some(Kind::Portable) | Some(Kind::Port) => man.name.clone(),
            _ => format!("{} — Setup", man.name),
        };
        for table in vi.strings.iter_mut() {
            table.strings.insert("FileDescription".into(), what.clone());
            table.strings.insert("ProductName".into(), man.name.clone());
            table.strings.insert("ProductVersion".into(), man.version.clone());
            table.strings.insert("FileVersion".into(), man.version.clone());
            table.strings.insert("CompanyName".into(), if man.publisher.is_empty() { "TAMGA".into() } else { man.publisher.clone() });
            table.strings.insert("LegalCopyright".into(), man.publisher.clone());
        }
        let _ = res.set_version_info(&vi);
    }
    image.set_resource_directory(res).map_err(|e| anyhow::anyhow!("ressources : {e}"))?;
    let mut out = Vec::new();
    image.write_writer(&mut out).map_err(|e| anyhow::anyhow!("lanceur Windows : {e}"))?;
    Ok(out)
}

/// Fabrique le .exe : `files` = (chemin dans l'archive avec « / », contenu).
pub fn build(man: &Manifest, files: Vec<(String, Source)>, icon_ico: Option<&[u8]>, out: &Path, progress: &dyn Fn(&str)) -> Result<u64> {
    let stub = stub_for(man, icon_ico)?;
    // 1. Archive des fichiers (à côté du résultat, puis recopiée à la suite du lanceur).
    let dir = out.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir)?;
    let mut zipf = tempfile::tempfile_in(dir).or_else(|_| tempfile::tempfile())?;
    let mut installed = 0u64;
    {
        let mut w = zip::ZipWriter::new(&mut zipf);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(false);
        let mut buf = vec![0u8; 256 * 1024];
        for (name, src) in files {
            progress(&name);
            let size = match &src {
                Source::Bytes(b) => b.len() as u64,
                Source::File(p) => std::fs::metadata(p).map(|m| m.len()).unwrap_or(0),
            };
            installed += size;
            let o = if size >= 0xFFFF_FFFF { opts.large_file(true) } else { opts };
            w.start_file(name.trim_start_matches('/'), o)?;
            match src {
                Source::Bytes(b) => w.write_all(&b)?,
                Source::File(p) => {
                    let mut f = std::fs::File::open(&p).with_context(|| format!("{}", p.display()))?;
                    loop {
                        let n = f.read(&mut buf)?;
                        if n == 0 {
                            break;
                        }
                        w.write_all(&buf[..n])?;
                    }
                }
            }
        }
        w.finish()?;
    }
    let zip_len = zipf.seek(std::io::SeekFrom::End(0))?;
    zipf.rewind()?;
    // Empreinte du contenu : dossier des programmes portables (une version = un dossier).
    let mut hasher = Sha256::new();
    {
        let mut buf = vec![0u8; 1024 * 1024];
        loop {
            let n = zipf.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
    }
    zipf.rewind()?;
    let mut man = man.clone();
    man.format = tamga_sfx::FORMAT;
    man.installed_size = installed;
    man.content_hash = hex::encode(hasher.finalize());
    let mj = serde_json::to_vec(&man)?;
    // 2. Lanceur + archive + description + pied.
    let tmp = out.with_extension("exe.part");
    {
        let mut w = std::io::BufWriter::new(std::fs::File::create(&tmp).with_context(|| format!("{}", tmp.display()))?);
        w.write_all(&stub)?;
        std::io::copy(&mut zipf, &mut w)?;
        w.write_all(&mj)?;
        let footer = tamga_sfx::Footer { payload_offset: stub.len() as u64, payload_len: zip_len, manifest_offset: stub.len() as u64 + zip_len, manifest_len: mj.len() as u64, format: tamga_sfx::FORMAT };
        w.write_all(&footer.to_bytes())?;
        w.flush()?;
    }
    std::fs::rename(&tmp, out)?;
    let size = std::fs::metadata(out)?.len();
    crate::vlog!("windows", "{} écrit ({} octets, {} fichiers installés : {} octets)", out.display(), size, man.name, installed);
    Ok(size)
}

/// Relit la description d'un .exe fabriqué par TAMGA (tests, vérifications).
pub fn read_manifest(path: &Path) -> Result<Option<Manifest>> {
    let mut f = std::fs::File::open(path)?;
    Ok(tamga_sfx::Footer::read(&mut f)?.map(|(_, m)| m))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_and_read_back() {
        if !available() {
            eprintln!("winstub absent : test sauté");
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let out = d.path().join("Bonjour-Setup.exe");
        let man = Manifest { kind: Some(Kind::Setup), id: "bonjour".into(), name: "Bonjour".into(), version: "1.2".into(), launch: Launch { exe: "app.exe".into(), ..Default::default() }, ..Default::default() };
        let icon = crate::icons::ico(&crate::icons::generated("Bonjour")).unwrap();
        build(&man, vec![("app.exe".into(), Source::Bytes(b"MZ fake".to_vec())), ("doc/lisez-moi.txt".into(), Source::Bytes(b"bonjour".to_vec()))], Some(&icon), &out, &|_| {}).unwrap();
        let m = read_manifest(&out).unwrap().unwrap();
        assert_eq!(m.name, "Bonjour");
        assert_eq!(m.installed_size, 14);
        assert_eq!(m.content_hash.len(), 64);
        let data = std::fs::read(&out).unwrap();
        assert_eq!(&data[..2], b"MZ");
        // L'icône et les informations de version sont dans le lanceur.
        let img = editpe::Image::parse(&data[..]).unwrap();
        let res = img.resource_directory().unwrap();
        assert!(res.get_main_icon().unwrap().is_some());
        let vi = res.get_version_info().unwrap().unwrap();
        assert_eq!(vi.strings[0].strings.get("ProductName").map(String::as_str), Some("Bonjour"));
    }
}
