//! AppImage : lecture (sans la lancer) et création.
//! AppImage: reading (without running it) and writing.
//!
//! Une AppImage (type 2) = un petit programme de démarrage (« runtime ») suivi d'un système de
//! fichiers SquashFS qui contient le dossier de l'application (AppDir : AppRun, un .desktop,
//! une icône, usr/…).
//!  - Lecture : TAMGA lit le SquashFS directement (rien n'est exécuté) et en fait un paquet :
//!    l'AppDir dans /opt/<nom>, une commande /usr/bin/<nom>, l'entrée de menu et l'icône.
//!  - Écriture : TAMGA range le paquet dans un AppDir, y ajoute les bibliothèques qui ne sont
//!    pas sûres d'être présentes partout (prises sur cet ordinateur), un AppRun, le .desktop et
//!    l'icône, puis écrit le SquashFS derrière le runtime officiel (AppImage/type2-runtime, MIT).

use crate::model::{Format, Metadata, Package};
use crate::tree::{Entry, Kind, Tree};
use anyhow::{bail, Context, Result};
use backhand::{FilesystemCompressor, FilesystemReader, FilesystemWriter, InnerNode, NodeHeader};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;

/* ------------------------------------------------------------------ lecture */

/// Signature intégrée à une AppImage (appimagetool --sign) : section « .sha256_sig » (signature
/// OpenPGP séparée) et « .sig_key » (clé publique de l'éditeur). La signature porte sur l'empreinte
/// SHA-256 du fichier, écrite en hexadécimal, ces deux sections remplies de zéros.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct AppImageSig {
    /// Empreinte de la clé qui a signé.
    pub fingerprint: String,
    /// Nom de la clé (« Éditeur <adresse> »).
    #[serde(default)]
    pub signer: String,
    /// La signature correspond au fichier.
    pub valid: bool,
}

/// Sections ELF d'un programme (nom → position, taille), lues dans son début.
fn elf_sections(path: &Path) -> Option<Vec<(String, u64, u64)>> {
    let mut head = Vec::new();
    std::fs::File::open(path).ok()?.take(4 * 1024 * 1024).read_to_end(&mut head).ok()?;
    let elf = goblin::elf::Elf::parse(&head).ok()?;
    Some(elf.section_headers.iter().filter_map(|sh| elf.shdr_strtab.get_at(sh.sh_name).map(|n| (n.to_string(), sh.sh_offset, sh.sh_size))).collect())
}

/// Qui a signé une AppImage (empreinte, nom), sans vérifier le fichier (rapide). None : pas signée.
pub fn signed_by(path: &Path) -> Option<(String, String)> {
    let secs = elf_sections(path)?;
    let find = |n: &str| secs.iter().find(|(name, _, _)| name == n).map(|(_, o, l)| (*o, *l));
    let (so, sl) = find(".sha256_sig")?;
    let (ko, kl) = find(".sig_key")?;
    let mut f = std::fs::File::open(path).ok()?;
    let mut read_at = |o: u64, l: u64| -> Option<Vec<u8>> {
        let mut b = vec![0u8; l.min(1024 * 1024) as usize];
        f.seek(SeekFrom::Start(o)).ok()?;
        f.read_exact(&mut b).ok()?;
        let end = b.iter().rposition(|x| *x != 0).map(|i| i + 1).unwrap_or(0);
        b.truncate(end);
        Some(b)
    };
    let sig = read_at(so, sl)?;
    if sig.is_empty() {
        return None;
    }
    let ring = crate::signature::Keyring::parse(&read_at(ko, kl)?).ok()?;
    let fp = crate::signature::issuers_detached(&sig).into_iter().next().or_else(|| ring.info().first().map(|k| k.fingerprint.clone()))?;
    Some((ring.user(&fp), fp))
}

/// Lit et vérifie la signature intégrée à une AppImage. None : pas signée.
pub fn signature(path: &Path) -> Result<Option<AppImageSig>> {
    let Some(secs) = elf_sections(path) else { return Ok(None) };
    let find = |n: &str| secs.iter().find(|(name, _, _)| name == n).map(|(_, o, l)| (*o, *l));
    let (Some((so, sl)), Some((ko, kl))) = (find(".sha256_sig"), find(".sig_key")) else { return Ok(None) };
    let mut f = std::fs::File::open(path)?;
    let mut read_at = |o: u64, l: u64| -> Result<Vec<u8>> {
        let mut b = vec![0u8; l.min(1024 * 1024) as usize];
        f.seek(SeekFrom::Start(o))?;
        f.read_exact(&mut b)?;
        let end = b.iter().rposition(|x| *x != 0).map(|i| i + 1).unwrap_or(0);
        b.truncate(end);
        Ok(b)
    };
    let sig = read_at(so, sl)?;
    if sig.is_empty() {
        return Ok(None);
    }
    let key = read_at(ko, kl)?;
    let ring = crate::signature::Keyring::parse(&key).context("err.appimage_sig_key")?;
    // Empreinte du fichier, les deux sections remplies de zéros (comme au moment de la signature).
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    let mut r = BufReader::new(std::fs::File::open(path)?);
    let mut pos: u64 = 0;
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        for (o, l) in [(so, sl), (ko, kl)] {
            let (a, b) = (o.max(pos), (o + l).min(pos + n as u64));
            if a < b {
                buf[(a - pos) as usize..(b - pos) as usize].fill(0);
            }
        }
        h.update(&buf[..n]);
        pos += n as u64;
    }
    let hex_digest = hex::encode(h.finalize());
    let who = crate::signature::issuers_detached(&sig);
    match ring.verify_detached(hex_digest.as_bytes(), &sig) {
        Ok(fp) => Ok(Some(AppImageSig { signer: ring.user(&fp), fingerprint: fp, valid: true })),
        Err(_) => {
            let fp = who.first().cloned().or_else(|| ring.info().first().map(|k| k.fingerprint.clone())).unwrap_or_default();
            Ok(Some(AppImageSig { signer: ring.user(&fp), fingerprint: fp, valid: false }))
        }
    }
}

/// Début du SquashFS : juste après le runtime, c'est-à-dire à la fin de son fichier ELF
/// (table des sections, qui est en dernier).
pub fn squashfs_offset(path: &Path) -> Result<u64> {
    let mut f = std::fs::File::open(path)?;
    let mut h = [0u8; 64];
    f.read_exact(&mut h).context("err.appimage_bad")?;
    if &h[0..4] != b"\x7fELF" {
        bail!("err.appimage_bad");
    }
    let is64 = h[4] == 2;
    let le = h[5] == 1;
    let u16_at = |o: usize| if le { u16::from_le_bytes([h[o], h[o + 1]]) } else { u16::from_be_bytes([h[o], h[o + 1]]) } as u64;
    let u32_at = |o: usize| {
        let b = [h[o], h[o + 1], h[o + 2], h[o + 3]];
        (if le { u32::from_le_bytes(b) } else { u32::from_be_bytes(b) }) as u64
    };
    let u64_at = |o: usize| {
        let mut b = [0u8; 8];
        b.copy_from_slice(&h[o..o + 8]);
        if le { u64::from_le_bytes(b) } else { u64::from_be_bytes(b) }
    };
    let (shoff, shentsize, shnum) = if is64 { (u64_at(0x28), u16_at(0x3A), u16_at(0x3C)) } else { (u32_at(0x20), u16_at(0x2E), u16_at(0x30)) };
    let off = shoff + shentsize * shnum;
    let mut magic = [0u8; 4];
    f.seek(SeekFrom::Start(off))?;
    f.read_exact(&mut magic).context("err.appimage_bad")?;
    if &magic != b"hsqs" {
        bail!("err.appimage_type1");
    }
    Ok(off)
}

/// Champs de la section [Desktop Entry] d'un fichier .desktop.
pub fn desktop_fields(text: &str) -> BTreeMap<String, String> {
    let mut m = BTreeMap::new();
    let mut inside = false;
    for l in text.lines() {
        let l = l.trim();
        if l.starts_with('[') {
            inside = l == "[Desktop Entry]";
            continue;
        }
        if inside {
            if let Some((k, v)) = l.split_once('=') {
                m.entry(k.trim().to_string()).or_insert_with(|| v.trim().to_string());
            }
        }
    }
    m
}

/// Lit une AppImage sans la lancer et en fait un paquet installable.
pub fn read(path: &Path) -> Result<Package> {
    let off = squashfs_offset(path)?;
    let file = BufReader::new(std::fs::File::open(path)?);
    let fs = FilesystemReader::from_reader_with_offset(file, off).map_err(|e| anyhow::anyhow!("err.appimage_bad: {e}"))?;
    // Contenu d'un fichier de l'AppDir (en suivant les liens : à la racine, le .desktop et
    // l'icône sont souvent des liens vers usr/share/…).
    let nodes: BTreeMap<String, &backhand::Node<backhand::SquashfsFileReader>> =
        fs.files().map(|n| (n.fullpath.to_string_lossy().trim_start_matches('/').to_string(), n)).collect();
    let content = |rel: &str| -> Option<Vec<u8>> {
        let mut cur = rel.to_string();
        for _ in 0..8 {
            match &nodes.get(&cur)?.inner {
                InnerNode::File(f) => {
                    let mut v = Vec::new();
                    fs.file(f).reader().read_to_end(&mut v).ok()?;
                    return Some(v);
                }
                InnerNode::Symlink(s) => {
                    let link = s.link.to_string_lossy().into_owned();
                    let base = cur.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default();
                    let joined = if link.starts_with('/') { link.trim_start_matches('/').to_string() } else if base.is_empty() { link } else { format!("{base}/{link}") };
                    let mut parts: Vec<&str> = Vec::new();
                    for c in joined.split('/') {
                        match c {
                            "" | "." => {}
                            ".." => {
                                parts.pop();
                            }
                            x => parts.push(x),
                        }
                    }
                    cur = parts.join("/");
                }
                _ => return None,
            }
        }
        None
    };
    // Fichier .desktop à la racine de l'AppDir : nom, icône, version.
    let desktop_text = nodes
        .keys()
        .find(|k| !k.contains('/') && k.ends_with(".desktop"))
        .and_then(|k| content(k))
        .map(|v| String::from_utf8_lossy(&v).into_owned())
        .unwrap_or_default();
    let d = desktop_fields(&desktop_text);
    let stem = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut stem = stem.trim_end_matches(".AppImage").trim_end_matches(".appimage").to_string();
    // « appimagetool-x86_64 », « Jeu-1.2-linux-amd64 » : le processeur n'est pas une version.
    for suffix in ["x86_64", "x86-64", "amd64", "aarch64", "arm64", "armhf", "armv7l", "i686", "i386", "linux", "x64"] {
        for sep in ['-', '_', '.'] {
            let s = format!("{sep}{suffix}");
            if stem.to_lowercase().ends_with(&s) {
                stem.truncate(stem.len() - s.len());
            }
        }
    }
    let (file_title, file_ver) = crate::capture::split_name_version(&stem);
    let title = d.get("Name").cloned().filter(|s| !s.is_empty()).unwrap_or(file_title);
    let name = crate::capture::package_name(d.get("X-AppImage-Name").unwrap_or(&title));
    let version = d.get("X-AppImage-Version").cloned().or(file_ver).unwrap_or_else(|| "1.0".into());
    let version = version.split(|c: char| c == ' ' || c == '/').next().unwrap_or("1.0").trim_start_matches('v').to_string();
    let dest = format!("opt/{name}");
    let mut tree = Tree::new()?;
    tree.insert(&dest, Entry::dir(0o755, 0));
    let icon_key = d.get("Icon").cloned().unwrap_or_default();
    // Icône de la racine (nom donné par le .desktop, sinon .DirIcon), liens suivis.
    let mut icon: Option<(String, Vec<u8>)> = None;
    for (file, ext) in [(format!("{icon_key}.svg"), "svg"), (format!("{icon_key}.png"), "png")] {
        if icon.is_none() && !icon_key.is_empty() {
            icon = content(&file).map(|v| (ext.to_string(), v));
        }
    }
    if icon.is_none() {
        icon = content(".DirIcon").map(|v| ((if v.starts_with(b"\x89PNG") { "png" } else { "svg" }).to_string(), v));
    }
    for node in fs.files() {
        let p = node.fullpath.to_string_lossy().into_owned();
        let rel = p.trim_start_matches('/');
        if rel.is_empty() {
            continue;
        }
        let target = format!("{dest}/{rel}");
        let mode = (node.header.permissions as u32) & 0o7777;
        let mtime = node.header.mtime as u64;
        match &node.inner {
            InnerNode::Dir(_) => tree.insert(&target, Entry::dir(mode | 0o755, mtime)),
            InnerNode::Symlink(s) => tree.insert(&target, Entry::symlink(&s.link.to_string_lossy(), mtime)),
            InnerNode::File(f) => {
                let mut r = fs.file(f).reader();
                let blob = tree.store.add_reader(&mut r)?;
                // Applications Electron : le bac à sable de Chrome doit appartenir à root, avec setuid.
                let m = if rel.ends_with("/chrome-sandbox") || rel == "chrome-sandbox" { 0o4755 } else { mode | 0o444 };
                tree.insert(&target, Entry::file(blob, m, mtime));
            }
            _ => {}
        }
    }
    if tree.get(&format!("{dest}/AppRun")).is_none() {
        bail!("err.appimage_bad");
    }
    // Commande pour la lancer, comme le ferait le runtime (APPDIR, ARGV0, OWD).
    let launcher = format!(
        "#!/bin/sh\n# Créé par TAMGA à partir d'une AppImage / created by TAMGA from an AppImage\nexport APPDIR=/{dest}\nexport ARGV0=\"$0\"\nexport OWD=\"$PWD\"\nexec /{dest}/AppRun \"$@\"\n"
    );
    tree.add_file_bytes(&format!("usr/bin/{name}"), launcher.as_bytes(), 0o755, 0)?;
    let mut has_icon = false;
    if let Some((ext, data)) = icon {
        tree.add_file_bytes(&format!("usr/share/pixmaps/{name}.{ext}"), &data, 0o644, 0)?;
        has_icon = true;
    }
    // Entrée du menu : celle de l'AppImage, qui lance maintenant /usr/bin/<nom>.
    if !desktop_text.is_empty() {
        let mut out = String::new();
        let mut inside = false;
        for l in desktop_text.lines() {
            let t = l.trim();
            if t.starts_with('[') {
                inside = t == "[Desktop Entry]";
            }
            if inside && (t.starts_with("TryExec=") || t.starts_with("X-AppImage-")) {
                continue;
            }
            if t.starts_with("Exec=") {
                let args: Vec<&str> = t["Exec=".len()..].split_whitespace().skip(1).collect();
                out.push_str(&format!("Exec=/usr/bin/{name}{}{}\n", if args.is_empty() { "" } else { " " }, args.join(" ")));
            } else if inside && t.starts_with("Icon=") && has_icon {
                out.push_str(&format!("Icon={name}\n"));
            } else {
                out.push_str(l);
                out.push('\n');
            }
        }
        tree.add_file_bytes(&format!("usr/share/applications/{name}.desktop"), out.as_bytes(), 0o644, 0)?;
    }
    let e = crate::elf::scan(&tree);
    let meta = Metadata {
        name,
        version,
        release: "1".into(),
        arch: e.machine.clone().unwrap_or_else(|| "noarch".into()),
        summary: d.get("Comment").cloned().filter(|s| !s.is_empty()).unwrap_or(title),
        section: d.get("Categories").and_then(|c| c.split(';').next()).unwrap_or("misc").to_lowercase(),
        url: String::new(),
        origin_format: Some(Format::AppImage),
        ..Default::default()
    };
    Ok(Package { meta, tree, format: Format::AppImage, warnings: vec!["warn.appimage_read".into()] })
}

/* ------------------------------------------------------------------ écriture */

/// Bibliothèques présentes sur tous les systèmes, ou liées aux pilotes : jamais dans l'AppImage
/// (d'après la liste d'exclusion du projet AppImage).
const EXCLUDE: &[&str] = &[
    "ld-linux.so.2", "ld-linux-x86-64.so.2", "ld-linux-aarch64.so.1", "ld-linux-armhf.so.3", "ld-linux-riscv64-lp64d.so.1",
    "libanl.so.1", "libBrokenLocale.so.1", "libc.so.6", "libdl.so.2", "libm.so.6", "libmvec.so.1", "libnsl.so.1",
    "libpthread.so.0", "libresolv.so.2", "librt.so.1", "libthread_db.so.1", "libutil.so.1", "libcidn.so.1",
    "libgcc_s.so.1", "libstdc++.so.6", "libGL.so.1", "libEGL.so.1", "libGLX.so.0", "libGLdispatch.so.0", "libOpenGL.so.0",
    "libGLESv1_CM.so.1", "libGLESv2.so.2", "libdrm.so.2", "libgbm.so.1", "libvulkan.so.1", "libxcb.so.1", "libX11.so.6",
    "libX11-xcb.so.1", "libasound.so.2", "libfontconfig.so.1", "libfreetype.so.6", "libharfbuzz.so.0", "libexpat.so.1",
    "libuuid.so.1", "libcom_err.so.2", "libgpg-error.so.0", "libusb-1.0.so.0", "libudev.so.1", "libdbus-1.so.3",
    "libz.so.1", "libgmp.so.10", "libp11-kit.so.0", "libsystemd.so.0", "libwayland-client.so.0", "libwayland-egl.so.1",
    "libwayland-cursor.so.0", "libxkbcommon.so.0", "libgobject-2.0.so.0", "libglib-2.0.so.0", "libgio-2.0.so.0",
];

/// Modules qu'une bibliothèque charge elle-même pendant que le programme tourne (dlopen) : ils ne sont
/// pas dans ses dépendances, mais sans eux elle ne marche pas. NSS (navigateurs, programmes Electron)
/// charge sa partie cryptographique à côté de libnss3.so ; les fichiers .chk servent au mode FIPS.
const COMPANIONS: &[(&str, &[&str])] = &[(
    "libnss3.so",
    &["libsoftokn3.so", "libfreeblpriv3.so", "libfreebl3.so", "libnssdbm3.so", "libsoftokn3.chk", "libfreeblpriv3.chk", "libfreebl3.chk", "libnssdbm3.chk"],
)];

/// Bibliothèques de la glibc elle-même (toujours celles du système ou de la base).
pub(crate) fn is_glibc(soname: &str) -> bool {
    EXCLUDE[..18].contains(&soname) || soname.starts_with("libnss_") || soname.starts_with("ld-linux") || soname.starts_with("libc_malloc_debug")
}

pub(crate) fn excluded(soname: &str) -> bool {
    EXCLUDE.contains(&soname) || soname.starts_with("libnss_") || soname.starts_with("libnvidia") || soname.starts_with("libcuda")
}

/// Runtime officiel pour un processeur (inclus dans TAMGA, compressé).
fn runtime(arch: &str) -> Result<Vec<u8>> {
    let data: &[u8] = match arch {
        "x86_64" => include_bytes!("../assets/appimage/runtime-x86_64.xz"),
        "aarch64" => include_bytes!("../assets/appimage/runtime-aarch64.xz"),
        "armv7" => include_bytes!("../assets/appimage/runtime-armhf.xz"),
        "i686" => include_bytes!("../assets/appimage/runtime-i686.xz"),
        _ => bail!("err.appimage_arch: {arch}"),
    };
    let mut out = Vec::new();
    crate::compress::decoder(crate::compress::Codec::Xz, BufReader::new(data))?.read_to_end(&mut out)?;
    Ok(out)
}

/// Nom de fichier : « Nom-1.2.3-x86_64.AppImage » (noms de processeur du projet AppImage).
pub fn file_name(meta: &Metadata) -> String {
    let arch = match crate::version::canonical_arch(&meta.arch).as_str() {
        "armv7" => "armhf".to_string(),
        a => a.to_string(),
    };
    let title: String = meta.name.split(['-', '_']).filter(|w| !w.is_empty()).map(|w| {
        let mut c = w.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    }).collect::<Vec<_>>().join("_");
    let v = crate::version::deb_version(meta);
    let v = v.split_once(':').map(|(_, r)| r.to_string()).unwrap_or(v);
    format!("{title}-{v}-{arch}.AppImage")
}

/// Programme principal : celui du .desktop du paquet, sinon /usr/bin/<nom>, sinon le premier de /usr/bin.
pub(crate) fn main_program(tree: &Tree, meta: &Metadata) -> Option<(String, Option<String>)> {
    let in_tree = |p: &str| tree.get(p.trim_start_matches('/')).map(|e| !e.is_dir()).unwrap_or(false);
    for (p, e) in tree.entries.iter() {
        if !(p.starts_with("usr/share/applications/") && p.ends_with(".desktop")) {
            continue;
        }
        let Kind::File(b) = &e.kind else { continue };
        let text = String::from_utf8_lossy(&tree.store.read_all(b).ok()?).into_owned();
        let d = desktop_fields(&text);
        if d.get("NoDisplay").map(|v| v == "true").unwrap_or(false) {
            continue;
        }
        let exec = d.get("Exec")?.split_whitespace().next()?.trim_matches('"').to_string();
        let cand = if exec.starts_with('/') { exec.trim_start_matches('/').to_string() } else { format!("usr/bin/{exec}") };
        if in_tree(&cand) {
            return Some((cand, Some(p.clone())));
        }
    }
    let own = format!("usr/bin/{}", meta.name);
    if in_tree(&own) {
        return Some((own, None));
    }
    tree.entries.iter().find(|(p, e)| p.starts_with("usr/bin/") && !e.is_dir()).map(|(p, _)| (p.clone(), None))
}

/// Bibliothèques ajoutées à un paquet « autonome » (AppImage, Snap, Flatpak).
pub(crate) struct HostLibs {
    pub added: usize,
    pub missing: Vec<String>,
    /// Sous Windows : il en aurait fallu, mais il n'y a pas de bibliothèques Linux ici.
    pub windows: bool,
    /// Paquet pour un autre processeur : celles de cet ordinateur ne conviennent pas.
    pub other_arch: bool,
}

/// Ajoute dans `dir` (ex. « usr/lib ») les bibliothèques dont les programmes ont besoin, absentes
/// du paquet et pas dans la liste d'exclusion, prises sur cet ordinateur (même processeur).
pub(crate) fn add_host_libs(app: &mut Tree, dir: &str, arch: &str, sys: &crate::distro::SystemInfo) -> Result<HostLibs> {
    add_host_libs_except(app, dir, arch, sys, &|_| false)
}

/// Comme `add_host_libs`, sans les bibliothèques pour lesquelles `skip` répond oui (celles que
/// fournit déjà la base d'un Flatpak, par exemple).
pub(crate) fn add_host_libs_except(app: &mut Tree, dir: &str, arch: &str, sys: &crate::distro::SystemInfo, skip: &dyn Fn(&str) -> bool) -> Result<HostLibs> {
    let host = crate::version::canonical_arch(&sys.arch);
    let elf = crate::elf::scan(app);
    let mut r = HostLibs { added: 0, missing: Vec::new(), windows: false, other_arch: false };
    if cfg!(windows) {
        // Fabriqué sous Windows : pas de bibliothèques Linux à prendre sur cet ordinateur.
        r.windows = elf.needed.keys().any(|so| !excluded(so) && !skip(so) && !elf.provided.contains(so));
    } else if host == arch {
        let ld = crate::distro::LdCache::load();
        let mut todo: Vec<String> = elf.needed.keys().cloned().collect();
        let mut done: BTreeSet<String> = elf.provided.clone();
        while let Some(so) = todo.pop() {
            if !done.insert(so.clone()) || excluded(&so) || skip(&so) {
                continue;
            }
            match ld.find(&so, elf.is64) {
                Some(p) => {
                    let real = std::fs::canonicalize(&p).unwrap_or_else(|_| p.clone().into());
                    let mut f = std::fs::File::open(&real)?;
                    let b = app.store.add_reader(&mut f)?;
                    app.insert(&format!("{dir}/{so}"), Entry::file(b, 0o755, 0));
                    r.added += 1;
                    if let Ok(info) = crate::bundle::scan_lib(&real) {
                        todo.extend(info.needed.keys().cloned());
                    }
                    // Ses modules chargés en cours de route, pris dans le même dossier.
                    let host_dir = std::path::Path::new(&p).parent().map(|d| d.to_path_buf());
                    for (lib, mods) in COMPANIONS.iter().filter(|(l, _)| *l == so) {
                        let Some(hd) = &host_dir else { continue };
                        for m in mods.iter().filter(|m| !elf.provided.contains(**m)) {
                            let mp = hd.join(m);
                            let Ok(mreal) = std::fs::canonicalize(&mp) else { continue };
                            if app.get(&format!("{dir}/{m}")).is_some() || !done.insert(m.to_string()) {
                                continue;
                            }
                            let mut mf = std::fs::File::open(&mreal)?;
                            let mb = app.store.add_reader(&mut mf)?;
                            app.insert(&format!("{dir}/{m}"), Entry::file(mb, if m.ends_with(".so") { 0o755 } else { 0o644 }, 0));
                            r.added += 1;
                            crate::vlog!("paquet autonome", "{m} : module chargé par {lib}, ajouté aussi");
                            if m.ends_with(".so") {
                                if let Ok(info) = crate::bundle::scan_lib(&mreal) {
                                    todo.extend(info.needed.keys().cloned());
                                }
                            }
                        }
                    }
                }
                None => r.missing.push(so),
            }
        }
        if !r.missing.is_empty() {
            crate::vlog!("paquet autonome", "bibliothèques introuvables sur cet ordinateur : {}", r.missing.join(", "));
        }
    } else if !elf.needed.is_empty() {
        r.other_arch = true;
    }
    Ok(r)
}

/// Dossier des bibliothèques Debian/Ubuntu pour un processeur (« x86_64-linux-gnu »…).
pub(crate) fn multiarch(arch: &str) -> &'static str {
    match arch {
        "x86_64" => "x86_64-linux-gnu",
        "aarch64" => "aarch64-linux-gnu",
        "armv7" => "arm-linux-gnueabihf",
        "riscv64" => "riscv64-linux-gnu",
        "ppc64le" => "powerpc64le-linux-gnu",
        "s390x" => "s390x-linux-gnu",
        _ => "i386-linux-gnu",
    }
}

/// Entrée de menu et icône d'un paquet autonome.
pub(crate) struct DesktopIcon {
    /// Le .desktop du paquet ; s'il n'en a pas, un .desktop fait par TAMGA (programme en terminal).
    pub desktop: String,
    /// Le paquet avait-il son propre .desktop (programme à fenêtres) ?
    pub own_desktop: bool,
    pub icon_name: String,
    /// « png » ou « svg ».
    pub icon_ext: String,
    pub icon_data: Vec<u8>,
}

/// Le .desktop du programme principal et la plus grande icône du paquet portant son nom
/// (sinon une icône aux initiales).
pub(crate) fn desktop_and_icon(tree: &Tree, meta: &Metadata, main: &str, desktop_path: Option<String>) -> Result<DesktopIcon> {
    let name = &meta.name;
    let mut d = desktop_path
        .and_then(|p| match &tree.get(&p)?.kind {
            Kind::File(b) => tree.store.read_all(b).ok().map(|v| String::from_utf8_lossy(&v).into_owned()),
            _ => None,
        })
        .unwrap_or_default();
    let own_desktop = !d.is_empty();
    let fields = desktop_fields(&d);
    let icon_name = fields.get("Icon").cloned().filter(|s| !s.is_empty() && !s.contains('/')).unwrap_or_else(|| name.clone());
    if d.is_empty() {
        d = format!(
            "[Desktop Entry]\nType=Application\nName={}\nExec={}\nIcon={icon_name}\nTerminal=true\nCategories=Utility;\nComment={}\n",
            if meta.summary.is_empty() { name } else { &meta.summary },
            main.rsplit('/').next().unwrap_or(name),
            meta.summary
        );
    }
    if !d.contains("Categories=") {
        d.push_str("Categories=Utility;\n");
    }
    let mut best: Option<(u64, String)> = None;
    for (p, e) in tree.entries.iter() {
        let file = p.rsplit('/').next().unwrap_or(p);
        if (p.starts_with("usr/share/icons/") || p.starts_with("usr/share/pixmaps/")) && (file == format!("{icon_name}.png") || file == format!("{icon_name}.svg")) {
            let score = if file.ends_with(".svg") { u64::MAX } else { e.size() };
            if best.as_ref().map(|(s, _)| score > *s).unwrap_or(true) {
                best = Some((score, p.clone()));
            }
        }
    }
    let (icon_ext, icon_data) = match best.and_then(|(_, p)| match &tree.get(&p)?.kind {
        Kind::File(b) => tree.store.read_all(b).ok().map(|v| (p, v)),
        _ => None,
    }) {
        Some((p, v)) => (p.rsplit('.').next().unwrap_or("png").to_string(), v),
        None => ("png".to_string(), crate::icons::png(&crate::icons::generated(&meta.summary), 256)?),
    };
    Ok(DesktopIcon { desktop: d, own_desktop, icon_name, icon_ext, icon_data })
}

/// Écrit un système de fichiers SquashFS (fichiers à root, comme `mksquashfs -all-root`).
pub(crate) fn write_squashfs(app: &Tree, out: &Path, compressor: backhand::compression::Compressor) -> Result<()> {
    let mut w = FilesystemWriter::default();
    w.set_compressor(FilesystemCompressor::new(compressor, None).map_err(|e| anyhow::anyhow!("{e}"))?);
    w.set_root_mode(0o755);
    w.set_only_root_id();
    for (p, e) in app.entries.iter() {
        let h = NodeHeader::new((e.mode & 0o7777) as u16, 0, 0, e.mtime.min(u32::MAX as u64) as u32);
        let r = match &e.kind {
            Kind::Dir => w.push_dir(p, h),
            Kind::Symlink(t) => w.push_symlink(t.as_str(), p, h),
            Kind::File(b) => w.push_file_from_path(app.store.path(b), p, h),
        };
        r.map_err(|e| anyhow::anyhow!("{p} : {e}"))?;
    }
    let mut f = std::fs::File::create(out)?;
    w.write(&mut f).map_err(|e| anyhow::anyhow!("squashfs : {e}"))?;
    Ok(())
}

/// Écrit l'AppImage. Retourne les avertissements.
pub fn write(meta: &Metadata, tree: &Tree, glibc: Option<&str>, out: &Path, sys: &crate::distro::SystemInfo) -> Result<Vec<String>> {
    let arch = crate::version::canonical_arch(&meta.arch);
    let arch = if arch == "noarch" { crate::version::canonical_arch(&sys.arch) } else { arch };
    let rt = runtime(&arch)?;
    let mut warnings = vec!["warn.appimage_made".to_string()];
    let Some((main, desktop_path)) = main_program(tree, meta) else { bail!("err.appimage_no_program") };
    let name = meta.name.clone();
    let mut app = tree.clone_shallow();
    let libs = add_host_libs(&mut app, "usr/lib", &arch, sys)?;
    if libs.windows {
        warnings.push("warn.appimage_windows".into());
    }
    if libs.other_arch {
        warnings.push("warn.appimage_other_arch".into());
    }
    if libs.added > 0 {
        warnings.push(format!("warn.appimage_libs: {}", libs.added));
    }
    if !libs.missing.is_empty() {
        warnings.push(format!("warn.appimage_missing: {}", libs.missing.len()));
    }
    if let Some(g) = glibc {
        warnings.push(format!("warn.appimage_glibc: {g}"));
    }
    // AppRun : prépare les chemins puis lance le programme principal.
    let multi = multiarch(&arch);
    let apprun = format!(
        "#!/bin/sh\n# AppRun créé par TAMGA / created by TAMGA\nHERE=\"$(dirname \"$(readlink -f \"$0\")\")\"\nexport APPDIR=\"${{APPDIR:-$HERE}}\"\n\
         export PATH=\"$HERE/usr/bin:$HERE/usr/sbin:$HERE/bin:$PATH\"\n\
         export LD_LIBRARY_PATH=\"$HERE/usr/lib:$HERE/usr/lib/{multi}:$HERE/usr/lib64:$HERE/lib:$HERE/lib/{multi}:$HERE/lib64${{LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}}\"\n\
         export XDG_DATA_DIRS=\"$HERE/usr/share:${{XDG_DATA_DIRS:-/usr/local/share:/usr/share}}\"\n\
         {electron}exec \"$HERE/{main}\" \"$@\"\n",
        electron = crate::electron::launcher_flag(&format!("$HERE/{main}"))
    );
    app.add_file_bytes("AppRun", apprun.as_bytes(), 0o755, 0)?;
    // .desktop et icône à la racine (demandés par la norme AppImage).
    let di = desktop_and_icon(tree, meta, &main, desktop_path)?;
    app.add_file_bytes(&format!("{name}.desktop"), di.desktop.as_bytes(), 0o644, 0)?;
    let icon_file = format!("{}.{}", di.icon_name, di.icon_ext);
    app.add_file_bytes(&icon_file, &di.icon_data, 0o644, 0)?;
    app.insert(".DirIcon", Entry::symlink(&icon_file, 0));
    // Le système de fichiers SquashFS, derrière le runtime.
    let tmp = out.with_extension("squashfs-part");
    write_squashfs(&app, &tmp, backhand::compression::Compressor::Gzip)?;
    let mut o = std::fs::File::create(out)?;
    o.write_all(&rt)?;
    std::io::copy(&mut std::fs::File::open(&tmp)?, &mut o)?;
    drop(o);
    let _ = std::fs::remove_file(&tmp);
    crate::osfs::set_mode(out, 0o755);
    Ok(warnings)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Signature comme appimagetool --sign : empreinte SHA-256 (sections de signature et de clé
    /// remplies de zéros) écrite en hexadécimal, signée par gpg ; clé et signature dans leurs sections.
    #[test]
    fn embedded_signature() {
        if crate::distro::which("gpg").is_none() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("gnupg");
        std::fs::create_dir_all(&home).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700)).unwrap();
        }
        let gpg = |args: &[&str]| std::process::Command::new("gpg").env("GNUPGHOME", &home).args(["--batch", "--yes", "--pinentry-mode", "loopback", "--passphrase", ""]).args(args).output().unwrap();
        assert!(gpg(&["--quick-gen-key", "Éditeur d'essai <essai@example.org>", "ed25519", "sign", "never"]).status.success());
        // AppImage d'essai : le runtime, puis des données.
        let img = d.path().join("Essai-1.0-x86_64.AppImage");
        let mut bytes = runtime("x86_64").unwrap();
        bytes.extend_from_slice(&[7u8; 10000]);
        std::fs::write(&img, &bytes).unwrap();
        assert_eq!(signature(&img).unwrap(), None);
        let secs = elf_sections(&img).unwrap();
        let find = |n: &str| secs.iter().find(|(name, _, _)| name == n).map(|(_, o, l)| (*o as usize, *l as usize)).unwrap();
        let ((so, sl), (ko, kl)) = (find(".sha256_sig"), find(".sig_key"));
        use sha2::Digest;
        let hex_digest = hex::encode(sha2::Sha256::digest(&bytes));
        let digest_file = d.path().join("digest");
        std::fs::write(&digest_file, &hex_digest).unwrap();
        let sig_file = d.path().join("digest.asc");
        assert!(gpg(&["--armor", "--detach-sign", "--output", sig_file.to_str().unwrap(), digest_file.to_str().unwrap()]).status.success());
        let sig = std::fs::read(&sig_file).unwrap();
        let key = gpg(&["--armor", "--export"]).stdout;
        assert!(sig.len() <= sl && key.len() <= kl);
        bytes[so..so + sig.len()].copy_from_slice(&sig);
        bytes[ko..ko + key.len()].copy_from_slice(&key);
        std::fs::write(&img, &bytes).unwrap();
        let s = signature(&img).unwrap().unwrap();
        assert!(s.valid, "{s:?}");
        assert!(s.signer.contains("essai@example.org"), "{s:?}");
        // Une donnée changée : la signature ne correspond plus.
        let n = bytes.len();
        bytes[n - 1] = 8;
        std::fs::write(&img, &bytes).unwrap();
        assert!(!signature(&img).unwrap().unwrap().valid);
    }

    #[test]
    fn desktop_entry() {
        let d = desktop_fields("[Desktop Entry]\nName=Jeu\nExec=jeu %U\nIcon=jeu\n[Desktop Action x]\nName=Autre\n");
        assert_eq!(d["Name"], "Jeu");
        assert_eq!(d["Exec"], "jeu %U");
    }

    #[test]
    fn names() {
        let m = Metadata { name: "super-jeu".into(), version: "2.1".into(), release: "1".into(), arch: "x86_64".into(), ..Default::default() };
        assert_eq!(file_name(&m), "Super_Jeu-2.1-1-x86_64.AppImage");
        assert!(excluded("libc.so.6") && excluded("libnss_files.so.2") && !excluded("libcurl.so.4"));
        assert!(runtime("x86_64").unwrap().starts_with(b"\x7fELF"));
        assert!(runtime("riscv64").is_err());
    }

    /// Un programme qui utilise NSS (comme les programmes Electron) : libnss3.so est ajoutée avec les
    /// modules qu'elle charge elle-même (libsoftokn3.so…), sinon NSS ne démarre pas ailleurs.
    #[test]
    fn nss_modules() {
        let sys = crate::distro::SystemInfo::detect();
        let ld = crate::distro::LdCache::load();
        let (Some(nss), Some(smime)) = (ld.find("libnss3.so", true), ld.find("libsmime3.so", true)) else { return };
        if !std::path::Path::new(&nss).with_file_name("libsoftokn3.so").exists() || crate::version::canonical_arch(&sys.arch) != "x86_64" {
            return;
        }
        let mut app = Tree::new().unwrap();
        // libsmime3.so (dans l'arbre) a besoin de libnss3.so (prise sur cet ordinateur).
        let mut f = std::fs::File::open(std::fs::canonicalize(&smime).unwrap()).unwrap();
        let b = app.store.add_reader(&mut f).unwrap();
        app.insert("opt/prog/libsmime3.so", Entry::file(b, 0o755, 0));
        let r = add_host_libs(&mut app, "usr/lib", "x86_64", &sys).unwrap();
        assert!(r.added > 0);
        assert!(app.get("usr/lib/libnss3.so").is_some());
        assert!(app.get("usr/lib/libsoftokn3.so").is_some(), "module de NSS absent");
    }

    /// Paquet → AppImage → paquet : on retrouve les fichiers, la commande et le menu.
    #[test]
    fn round_trip() {
        let d = tempfile::tempdir().unwrap();
        let meta = Metadata { name: "bonjour".into(), version: "1.0".into(), release: "1".into(), arch: "x86_64".into(), summary: "Bonjour".into(), ..Default::default() };
        let pkg = crate::convert::package_from_parts(
            meta.clone(),
            &[
                ("usr/bin/bonjour", b"#!/bin/sh\necho bonjour\n", 0o755),
                ("usr/share/applications/bonjour.desktop", b"[Desktop Entry]\nType=Application\nName=Bonjour\nExec=bonjour\nIcon=bonjour\nCategories=Utility;\n", 0o644),
                ("usr/share/bonjour/data.txt", b"x", 0o644),
            ],
            Format::Deb,
        )
        .unwrap();
        let out = d.path().join(file_name(&meta));
        let sys = crate::distro::SystemInfo { arch: "x86_64".into(), ..Default::default() };
        write(&pkg.meta, &pkg.tree, None, &out, &sys).unwrap();
        assert_eq!(crate::detect::detect(&out), crate::detect::Detected::AppImage);
        // Installation de plusieurs paquets / logiciel suivi : l'AppImage est bien prise.
        let g = crate::multi::gather(std::slice::from_ref(&out), &sys).unwrap();
        assert_eq!(g.items.len(), 1);
        assert_eq!((g.items[0].name.as_str(), g.items[0].format), ("bonjour", Format::AppImage));
        let back = read(&out).unwrap();
        assert_eq!(back.meta.name, "bonjour");
        assert!(back.tree.get("opt/bonjour/AppRun").is_some());
        assert!(back.tree.get("opt/bonjour/usr/share/bonjour/data.txt").is_some());
        assert!(back.tree.get("usr/bin/bonjour").is_some());
        assert!(back.tree.get("usr/share/applications/bonjour.desktop").is_some());
        assert!(back.tree.get("usr/share/pixmaps/bonjour.png").is_some());
    }
}
