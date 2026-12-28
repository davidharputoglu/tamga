//! Graver et copier : images ISO (puis CD, DVD, Blu-ray et clés USB, version après version).
//! Burn and copy: ISO images (then CD, DVD, Blu-ray and USB drives, one release at a time).
//!
//! Linux : xorriso (projet libburnia), installé par TAMGA s'il manque.
//! Windows : IMAPI2, qui fait partie de Windows (rien à installer).

use anyhow::{anyhow, bail, Result};
use serde::Serialize;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Supports, du plus petit au plus grand : (nom, octets utilisables).
/// CD-R 80 min, DVD±R, DVD±R double couche, Blu-ray 25 Go, 50 Go, BDXL 100 Go.
pub const MEDIA: [(&str, u64); 6] = [
    ("cd", 360_000 * 2048),
    ("dvd", 2_295_104 * 2048),
    ("dvd_dl", 4_173_824 * 2048),
    ("bd", 12_219_392 * 2048),
    ("bd_dl", 24_438_784 * 2048),
    ("bd_xl", 48_878_592 * 2048),
];

/// Le plus petit disque où tient cette quantité de données (un peu de place gardée pour le système de
/// fichiers du disque), sinon None.
pub fn fits(bytes: u64) -> Option<&'static str> {
    let need = bytes + bytes / 50 + 2 * 1024 * 1024;
    MEDIA.iter().find(|(_, cap)| need <= *cap).map(|(n, _)| *n)
}

/// Lettres accentuées → lettres simples (pour le nom du disque).
fn fold(c: char) -> &'static str {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => "A",
        'æ' | 'Æ' => "AE",
        'ç' | 'Ç' | 'ć' | 'č' | 'Ć' | 'Č' => "C",
        'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' | 'ę' | 'ě' => "E",
        'ğ' | 'Ğ' => "G",
        'ì' | 'í' | 'î' | 'ï' | 'ı' | 'Ì' | 'Í' | 'Î' | 'Ï' | 'İ' => "I",
        'ñ' | 'Ñ' | 'ń' | 'ň' => "N",
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' => "O",
        'œ' | 'Œ' => "OE",
        'ş' | 'Ş' | 'ś' | 'š' | 'Ś' | 'Š' => "S",
        'ß' => "SS",
        'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => "U",
        'ý' | 'ÿ' | 'Ý' => "Y",
        'ž' | 'ź' | 'ż' | 'Ž' => "Z",
        _ => "",
    }
}

/// Nom du disque (« volume ») à partir d'un nom de dossier : majuscules, chiffres et « _ », 32 au plus
/// (ce que tous les lecteurs et tous les systèmes savent lire).
pub fn label_for(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_uppercase());
        } else if !fold(c).is_empty() {
            out.push_str(fold(c));
        } else if !out.ends_with('_') && !out.is_empty() {
            out.push('_');
        }
    }
    let out: String = out.trim_matches('_').chars().take(32).collect();
    let out = out.trim_end_matches('_').to_string();
    if out.is_empty() {
        "TAMGA".into()
    } else {
        out
    }
}

/// Nom du disque donné par l'utilisateur, rendu acceptable (même règle que label_for).
pub fn clean_label(label: &str) -> String {
    label_for(label)
}

/// Chemin libre : « nom.iso », sinon « nom (2).iso », « nom (3).iso »…
pub fn free_path(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{base}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..).map(|n| dir.join(format!("{base} ({n}).{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

/// Chemin complet sans le préfixe « \\?\ » que Windows ajoute aux chemins complets (IMAPI2, PowerShell
/// et l'Explorateur ne le comprennent pas toujours).
fn canonical(p: &Path) -> Option<PathBuf> {
    let c = std::fs::canonicalize(p).ok()?;
    let s = c.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => Some(PathBuf::from(rest)),
        _ => Some(c),
    }
}

/// Taille d'un dossier (fichiers, sous-dossiers compris ; les liens ne sont pas suivis).
pub fn folder_size(dir: &Path) -> (u64, usize) {
    let (mut bytes, mut files) = (0u64, 0usize);
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(m) = e.path().symlink_metadata() else { continue };
            if m.is_dir() {
                todo.push(e.path());
            } else {
                files += 1;
                bytes += m.len();
            }
        }
    }
    (bytes, files)
}

/// Ce que TAMGA comprend d'un dossier à mettre dans une image ISO.
#[derive(Clone, Debug, Serialize)]
pub struct FolderInfo {
    pub path: String,
    pub name: String,
    /// Nom du disque proposé.
    pub label: String,
    pub files: usize,
    pub bytes: u64,
    /// Plus petit disque où l'image tiendra (« cd », « dvd »…), sinon None (plus de 100 Go).
    pub fits: Option<String>,
    /// Image proposée : à côté du dossier, « nom.iso ».
    pub out: String,
}

pub fn folder_info(dir: &Path) -> Result<FolderInfo> {
    if !dir.is_dir() {
        bail!("err.disc_not_folder");
    }
    let dir = canonical(dir).unwrap_or_else(|| dir.to_path_buf());
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "disque".into());
    let (bytes, files) = folder_size(&dir);
    if files == 0 {
        bail!("err.disc_empty");
    }
    let parent = dir.parent().map(Path::to_path_buf).unwrap_or_else(|| dir.clone());
    let out = free_path(&parent, &name, "iso");
    Ok(FolderInfo {
        path: dir.to_string_lossy().into_owned(),
        label: label_for(&name),
        name,
        files,
        bytes,
        fits: fits(bytes).map(String::from),
        out: out.to_string_lossy().into_owned(),
    })
}

/// Outils qui manquent pour graver et faire des images (Linux : xorriso). Rien sous Windows.
pub fn tools_missing() -> Vec<&'static str> {
    tools_missing_for(false)
}

/// Outils qui manquent ; `raw` : graver une image secteur par secteur (CD audio, Vidéo CD…) demande cdrdao.
pub fn tools_missing_for(raw: bool) -> Vec<&'static str> {
    if cfg!(windows) {
        return vec![];
    }
    let mut need = vec!["xorriso"];
    if raw {
        need.push("cdrdao");
    }
    need.into_iter().filter(|t| crate::distro::which(t).is_none()).collect()
}

/// Installe les outils qui manquent (Linux, mot de passe administrateur). Erreur s'il en manque encore.
pub fn install_tools(sys: &crate::distro::SystemInfo, elevation: crate::install::Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    install_tools_for(sys, elevation, false, on_line)
}

/// Installe les outils qui manquent ; `raw` : cdrdao en plus (images gravées secteur par secteur).
pub fn install_tools_for(sys: &crate::distro::SystemInfo, elevation: crate::install::Elevation, raw: bool, on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    let missing = tools_missing_for(raw);
    if missing.is_empty() {
        return Ok(());
    }
    let Some(m) = crate::sysrepo::Manager::detect(sys) else { bail!("err.disc_need_xorriso") };
    let needs: Vec<crate::builddeps::Need> = missing.iter().map(|t| crate::builddeps::Need::Tool(t.to_string())).collect();
    crate::builddeps::install(&needs, m, elevation, on_line)?;
    let still = tools_missing_for(raw);
    if still.contains(&"xorriso") {
        bail!("err.disc_need_xorriso");
    }
    if !still.is_empty() {
        bail!("err.disc_need_cdrdao");
    }
    Ok(())
}

/// « xorriso : UPDATE :  18.86% done… » → 18.
fn xorriso_percent(line: &str) -> Option<u32> {
    let i = line.find("% done")?;
    let num: String = line[..i].chars().rev().take_while(|c| c.is_ascii_digit() || *c == '.').collect::<Vec<_>>().into_iter().rev().collect();
    num.parse::<f64>().ok().map(|p| p.clamp(0.0, 100.0) as u32)
}

/// L'image ne doit pas être rangée dans le dossier qu'elle copie (elle se copierait elle-même).
fn check_out(dir: &Path, out: &Path) -> Result<PathBuf> {
    let dir = canonical(dir).ok_or_else(|| anyhow!("err.disc_not_folder"))?;
    let parent = out.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let parent = canonical(parent).ok_or_else(|| anyhow!("err.disc_out_dir"))?;
    if parent.starts_with(&dir) {
        bail!("err.disc_out_inside");
    }
    Ok(parent.join(out.file_name().ok_or_else(|| anyhow!("err.disc_out_dir"))?))
}

/// Fait une image ISO d'un dossier. `progress(pourcentage)`. Retourne la taille de l'image.
/// Linux : ISO 9660 niveau 3 (fichiers de plus de 4 Go), Rock Ridge (noms, droits et liens de Linux) et
/// Joliet (noms longs pour Windows). Windows : ISO 9660 et UDF.
pub fn make_iso(dir: &Path, out: &Path, label: &str, progress: &dyn Fn(u32)) -> Result<u64> {
    let (_, files) = folder_size(dir);
    if files == 0 {
        bail!("err.disc_empty");
    }
    let out = check_out(dir, out)?;
    let dir = canonical(dir).unwrap_or_else(|| dir.to_path_buf());
    let dir = dir.as_path();
    let label = clean_label(label);
    // Un fichier déjà là est remplacé (l'interface propose toujours un nom libre).
    let _ = std::fs::remove_file(&out);
    crate::vlog!("graveur", "image ISO : {} → {} (nom du disque {label})", dir.display(), out.display());
    if cfg!(windows) {
        make_iso_windows(dir, &out, &label, progress)?;
    } else {
        make_iso_xorriso(dir, &out, &label, progress)?;
    }
    let size = std::fs::metadata(&out).map(|m| m.len()).map_err(|_| anyhow!("err.disc_iso_failed"))?;
    if size == 0 {
        bail!("err.disc_iso_failed");
    }
    progress(100);
    Ok(size)
}

/// Lance un programme et lit sa sortie d'erreur ligne par ligne ; retourne les dernières lignes si
/// le programme échoue.
pub(crate) fn run_lines(mut c: Command, on_line: &mut dyn FnMut(&str)) -> Result<(), String> {
    c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    let out = child.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut lines = Vec::new();
        if let Some(o) = out {
            for l in BufReader::new(o).lines().map_while(|l| l.ok()) {
                lines.push(l);
            }
        }
        lines
    });
    let mut last: Vec<String> = Vec::new();
    if let Some(e) = child.stderr.take() {
        // Lignes finies par « \n » ou « \r » (cdrdao réécrit son avancement sur la même ligne).
        let mut cur = Vec::new();
        let mut flush = |cur: &mut Vec<u8>, last: &mut Vec<String>| {
            if cur.is_empty() {
                return;
            }
            let l = String::from_utf8_lossy(cur).into_owned();
            cur.clear();
            crate::vlog!("graveur", "{l}");
            on_line(&l);
            last.push(l);
            if last.len() > 15 {
                last.remove(0);
            }
        };
        for b in BufReader::new(e).bytes().map_while(|b| b.ok()) {
            if b == b'\n' || b == b'\r' {
                flush(&mut cur, &mut last);
            } else {
                cur.push(b);
            }
        }
        flush(&mut cur, &mut last);
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    let mut outl = reader.join().unwrap_or_default();
    for l in &outl {
        crate::vlog!("graveur", "{l}");
        on_line(l);
    }
    if status.success() {
        Ok(())
    } else {
        outl.extend(last);
        let n = outl.len();
        Err(outl[n.saturating_sub(15)..].join("\n"))
    }
}

fn make_iso_xorriso(dir: &Path, out: &Path, label: &str, progress: &dyn Fn(u32)) -> Result<()> {
    if crate::distro::which("xorriso").is_none() {
        bail!("err.disc_need_xorriso");
    }
    let mut c = Command::new("xorriso");
    c.args(["-as", "mkisofs", "-r", "-J", "-joliet-long", "-iso-level", "3", "-V", label, "-o"]).arg(out).arg(dir);
    run_lines(c, &mut |l| {
        if let Some(p) = xorriso_percent(l) {
            progress(p.min(99));
        }
    })
    .map_err(|e| {
        let _ = std::fs::remove_file(out);
        anyhow!("err.disc_iso_failed: {e}")
    })
}

/// Windows : IMAPI2FS (MsftFileSystemImage) fait l'image ; un petit programme C# compilé par PowerShell
/// recopie le flux de l'image dans le fichier (méthode connue, sans rien installer).
const ISO_PS1: &str = r#"
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
public static class TamgaIso {
  public static void Save(object stream, string path, long total) {
    IStream s = (IStream)stream;
    byte[] buf = new byte[2048 * 512];
    IntPtr pRead = Marshal.AllocHGlobal(4);
    try {
      using (FileStream f = File.Create(path)) {
        long done = 0; int last = -1;
        while (true) {
          s.Read(buf, buf.Length, pRead);
          int n = Marshal.ReadInt32(pRead);
          if (n <= 0) break;
          f.Write(buf, 0, n);
          done += n;
          if (total > 0) {
            int pct = (int)(done * 100 / total);
            if (pct != last) { Console.Error.WriteLine("TAMGA-PCT " + pct); last = pct; }
          }
        }
      }
    } finally { Marshal.FreeHGlobal(pRead); }
  }
}
'@
$fsi = New-Object -ComObject IMAPI2FS.MsftFileSystemImage
# ISO 9660 + UDF : lisibles partout, noms longs et fichiers de plus de 4 Go (UDF).
$fsi.FileSystemsToCreate = 5
$fsi.FreeMediaBlocks = 0
$fsi.VolumeName = $env:TAMGA_LABEL
$fsi.Root.AddTree($env:TAMGA_SRC, $false)
$res = $fsi.CreateResultImage()
$total = [long]$res.TotalBlocks * [long]$res.BlockSize
[TamgaIso]::Save($res.ImageStream, $env:TAMGA_OUT, $total)
"#;

fn make_iso_windows(dir: &Path, out: &Path, label: &str, progress: &dyn Fn(u32)) -> Result<()> {
    let mut c = Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", ISO_PS1]);
    c.env("TAMGA_SRC", dir).env("TAMGA_OUT", out).env("TAMGA_LABEL", label);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // pas de fenêtre de console
    }
    run_lines(c, &mut |l| {
        if let Some(p) = l.trim().strip_prefix("TAMGA-PCT ").and_then(|p| p.trim().parse::<u32>().ok()) {
            progress(p.min(99));
        }
    })
    .map_err(|e| {
        let _ = std::fs::remove_file(out);
        anyhow!("err.disc_iso_failed: {e}")
    })
}

/* ------------------------------------------------------------------ graveurs et disques */

/// Un graveur (ou un lecteur) de CD, DVD, Blu-ray.
#[derive(Clone, Debug, Serialize, Default, PartialEq)]
pub struct Drive {
    /// Linux : /dev/sr0 (ou « stdio:fichier » pour les essais) ; Windows : identifiant IMAPI2.
    pub id: String,
    /// Marque et modèle : « ASUS DRW-24D5MT ».
    pub name: String,
    /// Linux : /dev/sr0 ; Windows : « E: ».
    pub place: String,
    /// Sait graver (sinon : lecteur seulement).
    pub burner: bool,
    pub media: Option<Media>,
}

/// Le disque qui est dans le graveur.
#[derive(Clone, Debug, Serialize, Default, PartialEq)]
pub struct Media {
    /// « CD-R », « DVD+RW », « BD-R »…
    pub kind: String,
    /// « cd », « dvd », « bd » ou « file » (essais).
    pub family: String,
    pub blank: bool,
    /// Réinscriptible (RW, RE, RAM) : peut être effacé.
    pub erasable: bool,
    /// Peut être gravé maintenant : vierge, resté ouvert (on y ajoute), ou réinscriptible (effacé).
    pub writable: bool,
    /// Déjà gravé mais resté ouvert : on peut y ajouter des fichiers.
    #[serde(default)]
    pub appendable: bool,
    /// Clôturé : plus rien ne peut y être ajouté.
    #[serde(default)]
    pub closed: bool,
    /// Place libre (octets), si on la connaît.
    pub free: Option<u64>,
    /// Place une fois effacé (octets), si on la connaît.
    pub capacity: Option<u64>,
}

/// Type de disque (nom court) → famille, réinscriptible, gravable.
fn kind_info(kind: &str) -> (&'static str, bool, bool) {
    let k = kind.to_ascii_uppercase();
    let family = if k.starts_with("CD") {
        "cd"
    } else if k.starts_with("DVD") {
        "dvd"
    } else if k.starts_with("BD") {
        "bd"
    } else if k == "FILE" {
        "file"
    } else {
        "other"
    };
    let erasable = k.contains("RW") || k.ends_with("-RE") || k.contains("RAM") || k == "FILE";
    let rom = k.ends_with("ROM");
    (family, erasable, !rom)
}

/// Place d'un disque d'un type donné, une fois effacé (pour un disque réinscriptible plein).
fn kind_capacity(kind: &str) -> Option<u64> {
    let k = kind.to_ascii_uppercase();
    let name = if k.starts_with("CD") {
        "cd"
    } else if k.starts_with("DVD") && k.contains("DL") {
        "dvd_dl"
    } else if k.starts_with("DVD") {
        "dvd"
    } else if k.starts_with("BD") {
        "bd"
    } else {
        return None;
    };
    MEDIA.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

#[cfg(test)]
fn media_from(kind: &str, blank: bool, free: Option<u64>) -> Media {
    media_state(kind, blank, false, false, free)
}

/// Disque réécrit sur place (DVD+RW, BD-RE, DVD-RAM, fichier d'essai) : toujours « ouvert ».
fn overwriteable(kind: &str) -> bool {
    let k = kind.to_ascii_uppercase();
    k.starts_with("DVD+RW") || k == "BD-RE" || k == "DVD-RAM" || k == "FILE"
}

/// Disque : vierge, resté ouvert, clôturé.
fn media_state(kind: &str, blank: bool, appendable: bool, closed: bool, free: Option<u64>) -> Media {
    let (family, erasable, recordable) = kind_info(kind);
    let appendable = recordable && !blank && !closed && (appendable || overwriteable(kind));
    Media {
        kind: kind.to_string(),
        family: family.into(),
        blank,
        erasable,
        writable: recordable && (blank || erasable || appendable),
        appendable,
        closed: closed && !blank,
        free,
        capacity: if erasable { kind_capacity(kind).or(free) } else { free },
    }
}

/// Propriétés udev d'un lecteur (« ID_CDROM_MEDIA_DVD_PLUS_RW=1 »…) → graveur et disque.
fn drive_from_udev(dev: &str, props: &str) -> Drive {
    let p: std::collections::HashMap<&str, &str> = props.lines().filter_map(|l| l.split_once('=')).collect();
    let on = |k: &str| p.get(k).is_some_and(|v| *v == "1");
    let burner = ["CD_R", "CD_RW", "DVD_R", "DVD_RW", "DVD_PLUS_R", "DVD_PLUS_RW", "DVD_RAM", "BD_R", "BD_RE"].iter().any(|k| on(&format!("ID_CDROM_{k}")));
    let vendor = p.get("ID_VENDOR").map(|v| v.replace("\\x20", " ")).unwrap_or_default();
    let model = p.get("ID_MODEL").map(|v| v.replace('_', " ")).unwrap_or_default();
    let name = format!("{} {}", vendor.trim(), model.trim()).trim().to_string();
    let media = if on("ID_CDROM_MEDIA") {
        const KINDS: [(&str, &str); 16] = [
            ("BD_RE", "BD-RE"),
            ("BD_R", "BD-R"),
            ("BD", "BD-ROM"),
            ("DVD_PLUS_RW_DL", "DVD+RW DL"),
            ("DVD_PLUS_R_DL", "DVD+R DL"),
            ("DVD_PLUS_RW", "DVD+RW"),
            ("DVD_PLUS_R", "DVD+R"),
            ("DVD_RW_RO", "DVD-RW"),
            ("DVD_RW_SEQ", "DVD-RW"),
            ("DVD_RW", "DVD-RW"),
            ("DVD_R", "DVD-R"),
            ("DVD_RAM", "DVD-RAM"),
            ("DVD", "DVD-ROM"),
            ("CD_RW", "CD-RW"),
            ("CD_R", "CD-R"),
            ("CD", "CD-ROM"),
        ];
        let kind = KINDS.iter().find(|(k, _)| on(&format!("ID_CDROM_MEDIA_{k}"))).map(|(_, n)| *n).unwrap_or("?");
        let state = p.get("ID_CDROM_MEDIA_STATE").copied().unwrap_or("");
        Some(media_state(kind, state == "blank", state == "appendable", state == "complete", None))
    } else {
        None
    };
    Drive { id: dev.into(), name: if name.is_empty() { dev.into() } else { name }, place: dev.into(), burner, media }
}

/// Lecteur d'essai (fichier) : TAMGA_DISC_TEST=stdio:/chemin/disque.img (essais sans vrai graveur).
fn test_drive() -> Option<Drive> {
    let id = std::env::var("TAMGA_DISC_TEST").ok().filter(|v| v.starts_with("stdio:"))?;
    let media = probe(&id).ok().flatten();
    Some(Drive { name: "Fichier d'essai / test file".into(), place: id.trim_start_matches("stdio:").into(), id, burner: true, media })
}

/// Le lecteur `id` : un de ceux de l'ordinateur, ou un fichier d'essai `stdio:/chemin` donné à la main.
fn find_drive(id: &str) -> Result<Drive> {
    if let Some(d) = drives().into_iter().find(|d| d.id == id) {
        return Ok(d);
    }
    if !cfg!(windows) && id.starts_with("stdio:") && Path::new(id.trim_start_matches("stdio:")).is_file() {
        let media = probe(id).ok().flatten();
        return Ok(Drive { name: "Fichier d'essai / test file".into(), place: id.trim_start_matches("stdio:").into(), id: id.into(), burner: true, media });
    }
    bail!("err.disc_no_drive")
}

/// Graveurs et lecteurs de cet ordinateur. Linux : rapide (udev, sans faire tourner le disque) ;
/// Windows : IMAPI2.
pub fn drives() -> Vec<Drive> {
    let mut out = Vec::new();
    if cfg!(windows) {
        out = windows_drives();
    } else {
        let mut devs: Vec<String> = std::fs::read_dir("/sys/block")
            .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("sr")).collect())
            .unwrap_or_default();
        devs.sort();
        for d in devs {
            let dev = format!("/dev/{d}");
            let props = Command::new("udevadm").args(["info", "--query=property", "--name", &dev]).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
            let drive = match props {
                Some(p) => drive_from_udev(&dev, &p),
                None => {
                    // Sans udev : nom lu dans /sys, disque lu par xorriso.
                    let rd = |f: &str| std::fs::read_to_string(format!("/sys/block/{d}/device/{f}")).unwrap_or_default().trim().to_string();
                    let name = format!("{} {}", rd("vendor"), rd("model")).trim().to_string();
                    Drive { id: dev.clone(), name: if name.is_empty() { dev.clone() } else { name }, place: dev.clone(), burner: true, media: probe(&dev).ok().flatten() }
                }
            };
            out.push(drive);
        }
    }
    if let Some(t) = test_drive() {
        out.push(t);
    }
    out
}

/// « 6232m free » → octets.
fn parse_size(s: &str) -> Option<u64> {
    let s = s.trim();
    let (num, unit) = s.split_at(s.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(s.len()));
    let n: f64 = num.parse().ok()?;
    let mul = match unit.trim().chars().next().map(|c| c.to_ascii_lowercase()) {
        Some('k') => 1024.0,
        Some('m') => 1024.0 * 1024.0,
        Some('g') => 1024.0 * 1024.0 * 1024.0,
        Some('t') => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        Some('s') => 2048.0,
        _ => 1.0,
    };
    Some((n * mul) as u64)
}

/// Sortie de « xorriso -outdev … » → disque (None : pas de disque).
fn media_from_xorriso(text: &str) -> Option<Media> {
    let field = |name: &str| text.lines().find_map(|l| l.strip_prefix(name).map(|v| v.trim().trim_start_matches(':').trim().to_string()));
    let current = field("Media current")?;
    if current.contains("is not present") || current.is_empty() {
        return None;
    }
    let kind = if current.starts_with("stdio file") {
        "FILE".to_string()
    } else {
        let c = current.replace("/DL", " DL");
        let first = c.split(" sequential").next().unwrap_or(&c).split(" restricted").next().unwrap_or(&c).split(" random").next().unwrap_or(&c).to_string();
        first.trim().to_string()
    };
    let status = field("Media status").unwrap_or_default();
    let blank = status.contains("is blank");
    let free = field("Media summary").and_then(|s| s.rsplit(',').next().map(|x| x.trim().trim_end_matches("free").trim().to_string())).and_then(|x| parse_size(&x));
    Some(media_state(&kind, blank, status.contains("is appendable"), status.contains("is closed"), free))
}

/// Le disque d'un graveur, lu précisément (place libre comprise). Linux : xorriso (s'il est là).
pub fn probe(id: &str) -> Result<Option<Media>> {
    if cfg!(windows) {
        return Ok(windows_drives().into_iter().find(|d| d.id == id).and_then(|d| d.media));
    }
    if crate::distro::which("xorriso").is_none() {
        bail!("err.disc_need_xorriso");
    }
    let o = Command::new("xorriso").args(["-outdev", id]).stdin(Stdio::null()).output()?;
    let text = String::from_utf8_lossy(&o.stdout).to_string() + &String::from_utf8_lossy(&o.stderr);
    crate::vlog!("graveur", "{id} : {}", text.lines().filter(|l| l.starts_with("Media")).collect::<Vec<_>>().join(" | "));
    if text.contains("Permission denied") {
        bail!("err.disc_no_access");
    }
    let mut m = media_from_xorriso(&text);
    // Essais : un « disque » fichier présenté comme un CD-R vierge (TAMGA_DISC_TEST_KIND=CD-R, ou
    // CD-R:/chemin pour ce seul fichier), pour essayer le CD audio jusqu'à cdrdao.
    let kind = std::env::var("TAMGA_DISC_TEST_KIND").unwrap_or_default();
    if id.starts_with("stdio:") && (kind == "CD-R" || kind.strip_prefix("CD-R:") == id.strip_prefix("stdio:")) {
        if let Some(m) = m.as_mut() {
            m.kind = "CD-R".into();
            m.family = "cd".into();
            m.erasable = false;
            m.free = m.free.map(|f| f.min(360_000 * 2048));
            m.capacity = Some(360_000 * 2048);
        }
    }
    Ok(m)
}

/// Façon de graver sur un disque qui n'est pas vierge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    /// Seulement sur un disque vierge.
    #[default]
    New,
    /// Ajouter aux fichiers d'un disque resté ouvert (ils restent).
    Append,
    /// Effacer d'abord un disque réinscriptible (l'utilisateur est d'accord).
    Erase,
}

/// Pourquoi on ne peut pas graver sur ce disque maintenant (None : on peut).
pub fn burn_problem(m: Option<&Media>, bytes: u64, way: Way) -> Option<&'static str> {
    let Some(m) = m else { return Some("err.disc_no_media") };
    if !m.writable {
        return Some(if m.kind.ends_with("ROM") { "err.disc_rom" } else { "err.disc_full" });
    }
    let room = if m.blank {
        m.free.or(m.capacity)
    } else if way == Way::Append && m.appendable {
        m.free
    } else if way == Way::Erase && m.erasable {
        m.capacity.or(m.free)
    } else if m.appendable {
        return Some("err.disc_appendable");
    } else if m.erasable {
        return Some("err.disc_not_blank");
    } else {
        return Some("err.disc_full");
    };
    if let Some(room) = room {
        if bytes + bytes / 50 + 2 * 1024 * 1024 > room {
            return Some("err.disc_too_big");
        }
    }
    None
}

/// Barre de remplissage : (place prise, place du disque) en octets, si on connaît la place du disque.
/// La place prise compte un peu de marge pour le système de fichiers, comme `burn_problem`.
pub fn fill(m: Option<&Media>, bytes: u64, way: Way) -> Option<(u64, u64)> {
    let m = m?;
    let need = bytes + bytes / 50 + 2 * 1024 * 1024;
    let room = if m.blank {
        m.free.or(m.capacity)
    } else if way == Way::Append && m.appendable {
        m.free
    } else if m.erasable {
        m.capacity.or(m.free)
    } else {
        None
    }?;
    Some((need, room))
}

/// Graveur proposé d'avance : celui qui a un disque vierge où tout tient, sinon un disque réinscriptible,
/// sinon le préféré (le dernier utilisé), sinon le premier graveur.
pub fn pick_drive<'a>(drives: &'a [Drive], bytes: u64, preferred: Option<&str>) -> Option<&'a Drive> {
    let burners: Vec<&Drive> = drives.iter().filter(|d| d.burner).collect();
    burners
        .iter()
        .find(|d| burn_problem(d.media.as_ref(), bytes, Way::New).is_none())
        .or_else(|| burners.iter().find(|d| burn_problem(d.media.as_ref(), bytes, Way::Append).is_none()))
        .or_else(|| burners.iter().find(|d| burn_problem(d.media.as_ref(), bytes, Way::Erase).is_none()))
        .or_else(|| preferred.and_then(|p| burners.iter().find(|d| d.id == p)))
        .or_else(|| burners.first())
        .copied()
}

/// Nom sur le disque de chaque fichier ou dossier choisi (deux fois le même nom : « nom (2) »).
pub fn disc_names(items: &[PathBuf]) -> Vec<(PathBuf, String)> {
    let mut seen = std::collections::HashSet::new();
    items
        .iter()
        .map(|p| {
            let base = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "disque".into());
            let mut name = base.clone();
            let mut n = 2;
            while !seen.insert(name.to_lowercase()) {
                name = match base.rsplit_once('.') {
                    Some((a, b)) if !a.is_empty() => format!("{a} ({n}).{b}"),
                    _ => format!("{base} ({n})"),
                };
                n += 1;
            }
            (p.clone(), name)
        })
        .collect()
}

/// Taille de fichiers et dossiers choisis.
pub fn items_size(items: &[PathBuf]) -> (u64, usize) {
    items.iter().fold((0, 0), |(b, f), p| {
        if p.is_dir() {
            let (b2, f2) = folder_size(p);
            (b + b2, f + f2)
        } else {
            (b + std::fs::metadata(p).map(|m| m.len()).unwrap_or(0), f + 1)
        }
    })
}

/// « xorriso : UPDATE : Writing:  16384s  11.2%  fifo… » → 11 ; « Blanking ( 12.3% done… » → 12.
fn xorriso_write_percent(line: &str) -> Option<(&'static str, u32)> {
    let stage = if line.contains("Writing:") {
        "write"
    } else if line.contains("Blanking") || line.contains("Formatting") {
        "erase"
    } else {
        return None;
    };
    let pct = line.split_whitespace().find(|w| w.ends_with('%') && w.len() > 1).and_then(|w| w.trim_end_matches('%').trim_start_matches('(').parse::<f64>().ok())?;
    Some((stage, pct.clamp(0.0, 100.0) as u32))
}

/// « xorriso : UPDATE :    6 of   57 MB written (fifo… » (gravure d'une image) → 10.
fn xorriso_mb_percent(line: &str) -> Option<u32> {
    let i = line.find(" MB written")?;
    let w: Vec<&str> = line[..i].split_whitespace().collect();
    let n = w.len();
    if n < 3 || w[n - 2] != "of" {
        return None;
    }
    let (done, total) = (w[n - 3].parse::<f64>().ok()?, w[n - 1].parse::<f64>().ok()?);
    (total > 0.0).then(|| (done * 100.0 / total).clamp(0.0, 100.0) as u32)
}

/// Pourquoi on ne peut pas effacer ce disque (None : on peut).
pub fn erase_problem(m: Option<&Media>) -> Option<&'static str> {
    let Some(m) = m else { return Some("err.disc_no_media") };
    if !m.erasable {
        return Some("err.disc_not_rw");
    }
    if m.blank {
        return Some("err.disc_already_blank");
    }
    None
}

/// Efface un disque réinscriptible (CD-RW, DVD±RW, BD-RE, DVD-RAM), rapidement ou complètement (plus
/// long : chaque secteur est réécrit), puis l'éjecte. `progress(« erase », pourcentage)`.
pub fn erase(id: &str, full: bool, progress: &dyn Fn(&str, u32)) -> Result<()> {
    crate::vlog!("graveur", "effacement de {id} (complet : {full})");
    if cfg!(windows) {
        let drive = windows_drives().into_iter().find(|d| d.id == id).ok_or_else(|| anyhow!("err.disc_no_drive"))?;
        if let Some(k) = erase_problem(drive.media.as_ref()) {
            bail!("{k}");
        }
        let mut c = powershell(BURN_PS1);
        c.env("TAMGA_MODE", "erase").env("TAMGA_DRIVE", id).env("TAMGA_FULL", if full { "1" } else { "0" });
        run_imapi(c, "cd", progress)?;
        progress("erase", 100);
        return Ok(());
    }
    if let Some(k) = erase_problem(probe(id)?.as_ref()) {
        bail!("{k}");
    }
    let mut c = Command::new("xorriso");
    c.args(["-abort_on", "FAILURE", "-outdev", id, "-blank", if full { "all" } else { "as_needed" }, "-eject", "all"]);
    run_lines(c, &mut |l| {
        if let Some((_, p)) = xorriso_write_percent(l) {
            progress("erase", p.min(99));
        }
    })
    .map_err(|e| anyhow!(xorriso_error(&e)))?;
    progress("erase", 100);
    Ok(())
}

/// Une image de disque (ISO 9660 ou UDF), d'après ses premiers secteurs.
pub fn is_disc_image(path: &Path) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let mut buf = vec![0u8; 2048 * 8];
    if f.seek(SeekFrom::Start(16 * 2048)).is_err() || f.read_exact(&mut buf).is_err() {
        return false;
    }
    (0..8).any(|i| {
        let id = &buf[i * 2048 + 1..i * 2048 + 6];
        id == b"CD001" || id == b"BEA01" || id == b"NSR02" || id == b"NSR03"
    })
}

/// Grave une image ISO telle quelle (distribution Linux, sauvegarde…). Le disque est éjecté à la fin.
/// Une image se grave sur un disque vierge, ou sur un disque réinscriptible effacé (pas d'ajout).
pub fn iso_problem(m: Option<&Media>, size: u64, erase: bool) -> Option<&'static str> {
    match burn_problem(m, size, if erase { Way::Erase } else { Way::New }) {
        Some("err.disc_appendable") => Some(if m.is_some_and(|m| m.erasable) { "err.disc_not_blank" } else { "err.disc_iso_blank" }),
        p => p,
    }
}

/// Grave une image ISO telle quelle. `close` : le disque est clôturé (plus rien ne pourra y être ajouté).
pub fn burn_iso(id: &str, iso: &Path, erase: bool, close: bool, progress: &dyn Fn(&str, u32)) -> Result<()> {
    let size = std::fs::metadata(iso).map_err(|_| anyhow!("err.disc_missing_file: {}", iso.display()))?.len();
    if !is_disc_image(iso) {
        bail!("err.disc_not_iso");
    }
    let o = options();
    crate::vlog!("graveur", "gravure de l'image {} ({size} octets) sur {id}, effacer : {erase}, clôturer : {close}, options : {o:?}", iso.display());
    if cfg!(windows) && o.simulate {
        bail!("err.disc_sim_windows");
    }
    if cfg!(windows) {
        let drive = windows_drives().into_iter().find(|d| d.id == id).ok_or_else(|| anyhow!("err.disc_no_drive"))?;
        if let Some(k) = iso_problem(drive.media.as_ref(), size, erase) {
            bail!("{k}");
        }
        let iso = canonical(iso).unwrap_or_else(|| iso.to_path_buf());
        let mut c = powershell(BURN_PS1);
        c.env("TAMGA_DRIVE", id)
            .env("TAMGA_LABEL", "")
            .env("TAMGA_PATHS", "")
            .env("TAMGA_NAMES", "")
            .env("TAMGA_ISO", &iso)
            .env("TAMGA_WAY", "new")
            .env("TAMGA_CLOSE", if close { "1" } else { "0" })
            .env("TAMGA_ERASE", if erase && !drive.media.as_ref().is_some_and(|m| m.blank) { "1" } else { "0" });
        #[cfg(windows)]
        imapi_options(&mut c, &o);
        run_imapi(c, drive.media.as_ref().map(|m| m.family.as_str()).unwrap_or("cd"), progress)?;
        progress("close", 100);
        #[cfg(windows)]
        if o.verify {
            let r = verify_iso_windows(id, &drive.place, &iso, progress);
            eject_windows(id);
            r?;
        }
        return Ok(());
    }
    let media = probe(id)?;
    if let Some(k) = iso_problem(media.as_ref(), size, erase) {
        bail!("{k}");
    }
    sim_check(media.as_ref(), erase)?;
    let dev = format!("dev={id}");
    let mut c = Command::new("xorriso");
    c.args(["-as", "cdrecord", "-v", &dev]);
    // Un essai n'efface rien.
    if !o.simulate && (erase || media.as_ref().is_some_and(|m| m.blank)) {
        c.arg("blank=as_needed");
    }
    // Sans clôture : session laissée ouverte (« -multi » de cdrecord).
    if !close {
        c.arg("-multi");
    }
    if let Some(k) = o.speed {
        c.arg(format!("speed={k}k"));
    }
    if o.simulate {
        c.arg("-dummy");
    }
    // Vérifiée : le disque reste dans le graveur pour être relu ; après un essai aussi (la vraie
    // gravure suit).
    let verify = o.verify && !o.simulate;
    if !verify && !o.simulate {
        c.arg("-eject");
    }
    c.arg(iso);
    let closing = std::cell::Cell::new(false);
    run_lines(c, &mut |l| {
        report_live(l, progress);
        if let Some(p) = xorriso_mb_percent(l) {
            progress("write", p.min(99));
        } else if let Some((stage, p)) = xorriso_write_percent(l) {
            progress(stage, p.min(99));
        } else if (l.contains("Thank you for being patient") || l.contains("Closing") || l.contains("Fixating")) && !closing.get() {
            closing.set(true);
            progress("close", 100);
        }
    })
    .map_err(|e| anyhow!(xorriso_error(&e)))?;
    progress("close", 100);
    #[cfg(not(windows))]
    if verify {
        let r = verify_iso_linux(id, iso, progress);
        eject_linux(id);
        r?;
        progress("verify", 100);
    }
    Ok(())
}

/// Erreur de xorriso → clé de message.
fn xorriso_error(text: &str) -> String {
    let t = text.to_lowercase();
    let key = if t.contains("exceeds free space") || t.contains("not enough free space") || t.contains("would exceed") {
        "err.disc_too_big"
    } else if t.contains("permission denied") {
        "err.disc_no_access"
    } else if t.contains("is not present") || t.contains("no media") {
        "err.disc_no_media"
    } else if t.contains("holds non-zero data") || t.contains("not blank") {
        "err.disc_not_blank"
    } else if t.contains("simulation") && t.contains("not supported") {
        "err.disc_sim_media"
    } else {
        "err.disc_burn_failed"
    };
    format!("{key}: {}", text.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n"))
}

/// Commande xorriso de la gravure de fichiers : nouveau disque (ou effacé), ou ajout à un disque resté
/// ouvert (« -dev » relit ce qu'il contient et y ajoute une session) ; clôturé ou laissé ouvert.
fn xorriso_burn_args(id: &str, items: &[PathBuf], label: &str, way: Way, blank: bool, close: bool) -> Vec<std::ffi::OsString> {
    let o = options();
    let mut a: Vec<std::ffi::OsString> = vec!["-abort_on".into(), "FAILURE".into()];
    // Vérifiée : une somme MD5 notée pour chaque fichier, relue après la gravure.
    if o.verify && !o.simulate {
        a.extend(["-md5".into(), "on".into()]);
    }
    if way == Way::Append && !blank {
        a.extend(["-dev".into(), id.into()]);
    } else {
        a.extend(["-outdev".into(), id.into()]);
        // Un essai n'efface rien.
        if !o.simulate && (way == Way::Erase || blank) {
            a.extend(["-blank".into(), "as_needed".into()]);
        }
    }
    if let Some(k) = o.speed {
        a.extend(["-speed".into(), format!("{k}k").into()]);
    }
    if o.simulate {
        a.extend(["-dummy".into(), "on".into()]);
    }
    a.extend(["-volid", label, "-joliet", "on", "-compliance", "joliet_long_names:iso_9660_level=3"].map(Into::into));
    for (p, name) in disc_names(items) {
        a.extend(["-map".into(), p.into_os_string(), format!("/{name}").into()]);
    }
    // Disque gardé dans le graveur pour être vérifié, ou après un essai (la vraie gravure suit).
    let keep = o.verify || o.simulate;
    a.extend(["-close", if close { "on" } else { "off" }].map(Into::into));
    a.extend(if keep { vec!["-commit".into()] } else { vec!["-commit_eject".into(), "all".into()] });
    a
}

/// Grave des fichiers et des dossiers (disque de données : CD, DVD, Blu-ray). `way` : disque vierge, ajout
/// à un disque resté ouvert, ou effacement d'abord d'un disque réinscriptible. `close` : disque clôturé
/// (plus rien ne pourra y être ajouté ; lisible partout). `progress(étape, pourcentage)` : « erase »,
/// « write », « close ». Le disque est éjecté à la fin.
pub fn burn_data(id: &str, items: &[PathBuf], label: &str, way: Way, close: bool, progress: &dyn Fn(&str, u32)) -> Result<()> {
    if items.is_empty() {
        bail!("err.disc_nothing");
    }
    for p in items {
        if !p.exists() {
            bail!("err.disc_missing_file: {}", p.display());
        }
    }
    let label = clean_label(label);
    let (bytes, _) = items_size(items);
    let o = options();
    crate::vlog!("graveur", "gravure de {} élément(s) ({} octets) sur {id}, nom {label}, façon {way:?}, clôturer : {close}, options : {o:?}", items.len(), bytes);
    if cfg!(windows) && o.simulate {
        bail!("err.disc_sim_windows");
    }
    if cfg!(windows) {
        return burn_data_windows(id, items, &label, way, close, progress);
    }
    let media = probe(id)?;
    if let Some(k) = burn_problem(media.as_ref(), bytes, way) {
        bail!("{k}");
    }
    sim_check(media.as_ref(), way == Way::Erase)?;
    let blank = media.as_ref().is_some_and(|m| m.blank);
    let mut c = Command::new("xorriso");
    c.args(xorriso_burn_args(id, items, &label, way, blank, close));
    let closing = std::cell::Cell::new(false);
    run_lines(c, &mut |l| {
        report_live(l, progress);
        if let Some((stage, p)) = xorriso_write_percent(l) {
            progress(stage, p.min(99));
        } else if (l.contains("Thank you for being patient") || l.contains("Closing")) && !closing.get() {
            closing.set(true);
            progress("close", 100);
        }
    })
    .map_err(|e| anyhow!(xorriso_error(&e)))?;
    progress("close", 100);
    #[cfg(not(windows))]
    if o.verify && !o.simulate {
        let r = verify_data_linux(id, progress);
        eject_linux(id);
        r?;
    }
    Ok(())
}

/* ------------------------------------------------------------------ options de gravure (comme Nero) */

/// Options de gravure : vitesse, simulation (laser éteint), vérification après la gravure.
#[derive(Clone, Debug, Default, Serialize, serde::Deserialize, PartialEq)]
pub struct BurnOptions {
    /// Vitesse en ko/s (1 000 octets par seconde) ; rien : la plus rapide.
    #[serde(default)]
    pub speed: Option<u32>,
    #[serde(default)]
    pub simulate: bool,
    #[serde(default)]
    pub verify: bool,
}

thread_local! {
    static OPTIONS: std::cell::RefCell<BurnOptions> = std::cell::RefCell::new(BurnOptions::default());
}

/// Les gravures lancées par `f` (dans ce fil) utilisent ces options.
pub fn with_options<T>(o: BurnOptions, f: impl FnOnce() -> T) -> T {
    let old = OPTIONS.with(|c| c.replace(o));
    let r = f();
    OPTIONS.with(|c| *c.borrow_mut() = old);
    r
}

fn options() -> BurnOptions {
    OPTIONS.with(|c| c.borrow().clone())
}

/// Une vitesse que le graveur accepte avec le disque qui est dedans.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Speed {
    /// ko/s (1 000 octets par seconde).
    pub kbps: u32,
    /// « 16 » pour 16x.
    pub x: f32,
}

/// Une fois (1x) en ko/s : CD 176,4 ; DVD 1 385 ; Blu-ray 4 495,5.
pub fn one_x(family: &str) -> f32 {
    match family {
        "dvd" => 1385.0,
        "bd" => 4495.5,
        _ => 176.4,
    }
}

/// « Write speed    :  22160k ,  16.0xD » → vitesses, sans doublons, de la plus lente à la plus rapide.
pub fn speeds_from_xorriso(text: &str) -> Vec<Speed> {
    let mut v: Vec<Speed> = Vec::new();
    for l in text.lines() {
        let l = l.trim();
        if !l.starts_with("Write speed") {
            continue;
        }
        let Some((_, rest)) = l.split_once(':') else { continue };
        let mut parts = rest.split(',');
        let kbps = parts.next().map(|k| k.trim().trim_end_matches('k')).and_then(|k| k.parse::<f32>().ok());
        let x = parts.next().map(|x| x.trim()).and_then(|x| x.split('x').next()).and_then(|x| x.trim().parse::<f32>().ok());
        if let (Some(k), Some(x)) = (kbps, x) {
            let k = k.round() as u32;
            if k > 0 && !v.iter().any(|s| s.kbps == k) {
                v.push(Speed { kbps: k, x });
            }
        }
    }
    v.sort_by_key(|s| s.kbps);
    v
}

#[cfg(windows)]
const SPEEDS_PS1: &str = r#"
$ErrorActionPreference = 'Stop'
$out = @()
try {
  $r = New-Object -ComObject IMAPI2.MsftDiscRecorder2
  $r.InitializeDiscRecorder($env:TAMGA_DRIVE)
  $f = New-Object -ComObject IMAPI2.MsftDiscFormat2Data
  $f.Recorder = $r
  foreach ($d in $f.SupportedWriteSpeedDescriptors) { $out += [int]$d.WriteSpeed }
} catch { }
ConvertTo-Json -InputObject @($out) -Compress
"#;

/// Les vitesses que le graveur accepte avec le disque qui est dedans (vide : on ne sait pas ; « la plus
/// rapide » reste possible).
pub fn speeds(id: &str) -> Result<Vec<Speed>> {
    #[cfg(windows)]
    {
        let family = windows_drives().into_iter().find(|d| d.id == id).and_then(|d| d.media).map(|m| m.family).unwrap_or_default();
        let o = powershell(SPEEDS_PS1).env("TAMGA_DRIVE", id).output()?;
        let list: Vec<u64> = serde_json::from_str(String::from_utf8_lossy(&o.stdout).trim()).unwrap_or_default();
        let mut v: Vec<Speed> = Vec::new();
        for sectors in list {
            let k = (sectors * 2048 / 1000) as u32;
            if k > 0 && !v.iter().any(|s| s.kbps == k) {
                v.push(Speed { kbps: k, x: ((k as f32 / one_x(&family)) * 10.0).round() / 10.0 });
            }
        }
        v.sort_by_key(|s| s.kbps);
        Ok(v)
    }
    #[cfg(not(windows))]
    {
        let o = Command::new("xorriso").args(["-abort_on", "NEVER", "-outdev", id, "-list_speeds"]).output()?;
        Ok(speeds_from_xorriso(&format!("{}\n{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))))
    }
}

/// Pourquoi la simulation (gravure d'essai, laser éteint) n'est pas possible (None : elle l'est).
pub fn simulate_problem(m: Option<&Media>) -> Option<&'static str> {
    if cfg!(windows) {
        return Some("err.disc_sim_windows");
    }
    let m = m?;
    // Les DVD+R/RW, DVD-RAM et Blu-ray ne connaissent pas l'écriture d'essai.
    (m.kind.starts_with("DVD+") || m.kind.contains("RAM") || m.family == "bd").then_some("err.disc_sim_media")
}

/// Simulation demandée : possible avec ce disque ? Un essai n'efface rien : un disque à effacer d'abord
/// est refusé (err.disc_sim_blank).
fn sim_check(m: Option<&Media>, must_erase: bool) -> Result<()> {
    if !options().simulate {
        return Ok(());
    }
    if let Some(k) = simulate_problem(m) {
        bail!("{k}");
    }
    if must_erase && !m.is_some_and(|m| m.blank) {
        bail!("err.disc_sim_blank");
    }
    Ok(())
}

/// Le nombre devant « % » après le mot `word` (« fifo  84% », « [buf  50%] »).
fn percent_after(line: &str, word: &str) -> Option<u32> {
    let i = line.find(word)? + word.len();
    let rest = line[i..].trim_start();
    let n: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    (!n.is_empty() && rest[n.len()..].starts_with('%')).then(|| n.parse().ok()).flatten()
}

/// Le tampon pendant la gravure : (tampon de TAMGA, tampon du graveur, vitesse réelle en « x »).
/// « Writing: 93648s 63.8% fifo 84% buf 50% 285.3xD », « 16 of 41 MB written (fifo 99%) [buf 50%] 9.1x. »,
/// cdrdao : « Wrote 12 of 650 MB (Buffers 100%  98%). ».
pub fn live_of(line: &str) -> Option<(Option<u32>, Option<u32>, Option<f32>)> {
    if let Some(i) = line.find("Buffers") {
        let nums: Vec<u32> = line[i + 7..].split_whitespace().take(2).filter_map(|w| w.trim_end_matches(|c| c == '%' || c == ')' || c == '.').parse().ok()).collect();
        return (nums.len() == 2).then(|| (Some(nums[0]), Some(nums[1]), None));
    }
    let fifo = percent_after(line, "fifo");
    let buf = percent_after(line, "buf");
    if fifo.is_none() && buf.is_none() {
        return None;
    }
    let speed = line.split_whitespace().rev().find_map(|w| {
        let (n, rest) = w.split_once('x')?;
        (rest.is_empty() || rest.chars().all(|c| matches!(c, 'C' | 'D' | 'B' | '.'))).then(|| n.parse::<f32>().ok()).flatten()
    });
    Some((fifo, buf, speed))
}

/// L'étape « live » envoyée avec l'avancement : « live 99 50 9.1 » (« - » quand on ne sait pas).
fn live_stage(fifo: Option<u32>, buf: Option<u32>, x: Option<f32>) -> String {
    let n = |v: Option<u32>| v.map_or("-".to_string(), |v| v.min(100).to_string());
    format!("live {} {} {}", n(fifo), n(buf), x.map_or("-".to_string(), |v| format!("{v:.1}")))
}

/// Envoie la ligne de tampon si `line` en contient une.
fn report_live(line: &str, progress: &dyn Fn(&str, u32)) {
    if let Some((f, b, x)) = live_of(line) {
        progress(&live_stage(f, b, x), 0);
    }
}

/// Vérifie une image gravée (Linux) : le disque est relu par morceaux (dans un fichier creux, qui ne
/// prend que la place du morceau) et comparé à l'image.
#[cfg(not(windows))]
fn verify_iso_linux(id: &str, iso: &Path, progress: &dyn Fn(&str, u32)) -> Result<()> {
    use std::io::{Read, Seek, SeekFrom};
    let size = std::fs::metadata(iso)?.len();
    let blocks = size.div_ceil(2048);
    progress("verify", 0);
    let tmp = tempfile::Builder::new().prefix("tamga-verif-").tempdir()?;
    let part = tmp.path().join("morceau.img");
    let chunk = 131_072u64; // 256 Mo
    let mut a = vec![0u8; 1 << 20];
    let mut b = vec![0u8; 1 << 20];
    let mut img = std::fs::File::open(iso)?;
    let mut start = 0u64;
    while start < blocks {
        let end = (start + chunk).min(blocks);
        // Le morceau relu est écrit à sa place dans un fichier creux (seul le morceau prend de la place).
        let _ = std::fs::remove_file(&part);
        let mut c = Command::new("xorriso");
        c.args(["-abort_on", "FAILURE", "-outdev", id, "-check_media", "use=outdev", "what=disc"]);
        c.arg(format!("min_lba={start}")).arg(format!("max_lba={}", end - 1)).arg(format!("data_to={}", part.display())).arg("--");
        run_lines(c, &mut |_| {}).map_err(|_| anyhow!("err.disc_verify"))?;
        let mut d = std::fs::File::open(&part).map_err(|_| anyhow!("err.disc_verify"))?;
        let mut at = start * 2048;
        let stop = (end * 2048).min(size);
        img.seek(SeekFrom::Start(at))?;
        d.seek(SeekFrom::Start(at))?;
        while at < stop {
            let n = ((stop - at) as usize).min(a.len());
            img.read_exact(&mut a[..n])?;
            if d.read_exact(&mut b[..n]).is_err() || a[..n] != b[..n] {
                bail!("err.disc_verify");
            }
            at += n as u64;
        }
        start = end;
        progress("verify", (start * 100 / blocks.max(1)) as u32);
    }
    Ok(())
}

/// Vérifie un disque de fichiers gravé (Linux) : chaque fichier relu et comparé à la somme MD5 notée en
/// gravant.
#[cfg(not(windows))]
fn verify_data_linux(id: &str, progress: &dyn Fn(&str, u32)) -> Result<()> {
    progress("verify", 0);
    let mut c = Command::new("xorriso");
    c.args(["-abort_on", "FAILURE", "-md5", "on", "-indev", id, "-check_md5_r", "SORRY", "/", "--"]);
    run_lines(c, &mut |_| {}).map_err(|_| anyhow!("err.disc_verify"))?;
    progress("verify", 100);
    Ok(())
}

#[cfg(not(windows))]
fn eject_linux(id: &str) {
    let _ = Command::new("xorriso").args(["-abort_on", "NEVER", "-outdev", id, "-eject", "all"]).output();
}

/// Compare un fichier ou un dossier à sa copie sur le disque (même contenu). Un nom trop long pour le
/// disque (Joliet : 64 caractères) est cherché par son début.
pub fn compare_tree(src: &Path, disc: &Path, done: &mut u64, total: u64, progress: &dyn Fn(&str, u32)) -> Result<()> {
    use std::io::Read;
    let disc = if disc.exists() {
        disc.to_path_buf()
    } else {
        let name = disc.file_name().map(|n| n.to_string_lossy().chars().take(60).collect::<String>()).unwrap_or_default();
        let parent = disc.parent().ok_or_else(|| anyhow!("err.disc_verify"))?;
        std::fs::read_dir(parent)
            .ok()
            .and_then(|r| r.flatten().map(|e| e.path()).find(|p| !name.is_empty() && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&name))))
            .ok_or_else(|| anyhow!("err.disc_verify"))?
    };
    if src.is_dir() {
        for e in std::fs::read_dir(src)?.flatten() {
            compare_tree(&e.path(), &disc.join(e.file_name()), done, total, progress)?;
        }
        return Ok(());
    }
    let mut a = std::fs::File::open(src)?;
    let mut b = std::fs::File::open(&disc).map_err(|_| anyhow!("err.disc_verify"))?;
    let (mut x, mut y) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    loop {
        let n = a.read(&mut x)?;
        if n == 0 {
            if b.read(&mut y[..1]).unwrap_or(0) != 0 {
                bail!("err.disc_verify");
            }
            break;
        }
        if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            bail!("err.disc_verify");
        }
        *done += n as u64;
        progress("verify", (*done * 100 / total.max(1)).min(99) as u32);
    }
    Ok(())
}

/// Windows : attend que le disque gravé soit lisible (« E:\ »), puis compare chaque élément. Si
/// Windows ne voit pas encore ce qui vient d'être gravé, le disque est éjecté puis rentré (un graveur
/// de portable : TAMGA demande de le rentrer à la main).
#[cfg(windows)]
fn verify_windows(id: &str, place: &str, pairs: &[(PathBuf, String)], progress: &dyn Fn(&str, u32)) -> Result<()> {
    progress("verify", 0);
    let root = PathBuf::from(format!("{}\\", place.trim_end_matches('\\')));
    let seen = || std::fs::read_dir(&root).is_ok() && pairs.first().is_none_or(|(_, n)| root.join(n).exists() || std::fs::read_dir(&root).map(|r| r.count() > 0).unwrap_or(false));
    let wait = |secs: u64| {
        let start = std::time::Instant::now();
        while !seen() {
            if start.elapsed().as_secs() > secs {
                return false;
            }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
        true
    };
    if !wait(30) {
        let _ = powershell("$r = New-Object -ComObject IMAPI2.MsftDiscRecorder2; $r.InitializeDiscRecorder($env:TAMGA_DRIVE); $r.EjectMedia(); Start-Sleep -Seconds 2; try { $r.CloseTray() } catch { }").env("TAMGA_DRIVE", id).output();
        progress("reload", 0);
        if !wait(180) {
            bail!("err.disc_verify");
        }
        progress("verify", 0);
    }
    let total: u64 = pairs.iter().map(|(p, _)| folder_size(p).0.max(std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))).sum();
    let mut done = 0;
    for (src, name) in pairs {
        compare_tree(src, &root.join(name), &mut done, total, progress)?;
    }
    progress("verify", 100);
    Ok(())
}

#[cfg(windows)]
fn eject_windows(id: &str) {
    let _ = powershell("$r = New-Object -ComObject IMAPI2.MsftDiscRecorder2; $r.InitializeDiscRecorder($env:TAMGA_DRIVE); $r.EjectMedia()").env("TAMGA_DRIVE", id).output();
}

/// Windows : l'image .iso montée par Windows, pour comparer son contenu au disque gravé.
#[cfg(windows)]
fn verify_iso_windows(id: &str, place: &str, iso: &Path, progress: &dyn Fn(&str, u32)) -> Result<()> {
    let script = "$ErrorActionPreference = 'Stop'; $i = Get-DiskImage -ImagePath $env:TAMGA_ISO; if (-not $i.Attached) { $i = Mount-DiskImage -ImagePath $env:TAMGA_ISO -PassThru }; for ($n = 0; $n -lt 10; $n++) { $l = ($i | Get-Volume).DriveLetter; if ($l) { break }; Start-Sleep -Seconds 1; $i = Get-DiskImage -ImagePath $env:TAMGA_ISO }; [string]$l";
    let o = powershell(script).env("TAMGA_ISO", iso).output()?;
    let letter = String::from_utf8_lossy(&o.stdout).trim().to_string();
    if letter.len() != 1 {
        bail!("err.disc_verify");
    }
    let src = PathBuf::from(format!("{letter}:\\"));
    let pairs: Vec<(PathBuf, String)> = std::fs::read_dir(&src)?.flatten().map(|e| (e.path(), e.file_name().to_string_lossy().into_owned())).collect();
    let r = verify_windows(id, place, &pairs, progress);
    let _ = powershell("Dismount-DiskImage -ImagePath $env:TAMGA_ISO | Out-Null").env("TAMGA_ISO", iso).output();
    r
}

/// Les réglages du programme de gravure de Windows (vitesse en secteurs par seconde, disque gardé dans
/// le graveur pour être vérifié).
#[cfg(windows)]
fn imapi_options(c: &mut Command, o: &BurnOptions) {
    c.env("TAMGA_SPEED", o.speed.map_or(0, |k| (k as u64 * 1000 / 2048) as u32).to_string());
    c.env("TAMGA_NOEJECT", if o.verify { "1" } else { "0" });
}

/* ------------------------------------------------------------------ copier un disque en image ISO */

/// Ce que TAMGA sait d'un disque à copier.
#[derive(Clone, Debug, Serialize, Default, PartialEq)]
pub struct CopyInfo {
    /// Nom du disque (« MES_PHOTOS »), sinon vide.
    pub label: String,
    /// Taille de l'image (octets).
    pub bytes: u64,
    /// Sessions (disque gravé plusieurs fois, laissé ouvert).
    pub sessions: u32,
    /// Image proposée : « NOM.iso » dans Téléchargements.
    pub out: String,
}

/// Chemin du lecteur pour le lire directement : Linux /dev/sr0 (ou le fichier d'essai) ; Windows \\.\E:.
fn device_path(d: &Drive) -> String {
    if let Some(f) = d.id.strip_prefix("stdio:") {
        return f.to_string();
    }
    if cfg!(windows) {
        let letter = d.place.split_whitespace().next().unwrap_or("").trim_end_matches('\\');
        return format!(r"\\.\{letter}");
    }
    d.id.clone()
}

/// Descripteur principal ISO 9660 (secteur 16) : nom du disque et taille.
fn read_pvd(dev: &str) -> Option<(String, u64)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(dev).ok()?;
    let mut b = vec![0u8; 2048];
    f.seek(SeekFrom::Start(16 * 2048)).ok()?;
    f.read_exact(&mut b).ok()?;
    if b[0] != 1 || &b[1..6] != b"CD001" {
        return None;
    }
    let blocks = u32::from_le_bytes([b[80], b[81], b[82], b[83]]) as u64;
    let block = u16::from_le_bytes([b[128], b[129]]) as u64;
    let label = String::from_utf8_lossy(&b[40..72]).trim().to_string();
    Some((label, blocks * if block == 0 { 2048 } else { block }))
}

/// Taille de ce qui est gravé sur le disque, d'après le système (Linux : /sys/block/srX/size).
fn written_size(d: &Drive) -> Option<u64> {
    if let Some(f) = d.id.strip_prefix("stdio:") {
        return std::fs::metadata(f).ok().map(|m| m.len());
    }
    if cfg!(windows) {
        return d.media.as_ref().and_then(|m| m.capacity.zip(m.free).map(|(t, f)| t.saturating_sub(f)).filter(|n| *n > 0));
    }
    let name = d.id.trim_start_matches("/dev/");
    std::fs::read_to_string(format!("/sys/block/{name}/size")).ok().and_then(|s| s.trim().parse::<u64>().ok()).map(|n| n * 512).filter(|n| *n > 0)
}

/// Nombre de sessions (Linux : udev).
fn session_count(d: &Drive) -> u32 {
    if cfg!(windows) || d.id.starts_with("stdio:") {
        return 1;
    }
    Command::new("udevadm")
        .args(["info", "--query=property", "--name", &d.id])
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).lines().find_map(|l| l.strip_prefix("ID_CDROM_MEDIA_SESSION_COUNT=").and_then(|v| v.parse().ok())))
        .unwrap_or(1)
}

/// Lit le disque d'un lecteur pour le copier : nom, taille, image proposée.
pub fn copy_info(id: &str) -> Result<CopyInfo> {
    let d = find_drive(id).map_err(|_| anyhow!("err.disc_no_reader"))?;
    if d.media.is_none() {
        bail!("err.disc_copy_no_media");
    }
    if d.media.as_ref().is_some_and(|m| m.blank) {
        bail!("err.disc_copy_blank");
    }
    let dev = device_path(&d);
    let pvd = read_pvd(&dev);
    if pvd.is_none() && !is_disc_image(Path::new(&dev)) {
        // Ni ISO 9660 ni UDF : CD audio, disque illisible, ou pas le droit de le lire.
        if std::fs::File::open(&dev).is_err() {
            bail!("err.disc_no_access");
        }
        bail!("err.disc_copy_no_files");
    }
    let sessions = session_count(&d);
    let bytes = match (&pvd, written_size(&d)) {
        (Some((_, n)), _) if sessions <= 1 => *n,
        (_, Some(n)) => n,
        (Some((_, n)), None) => *n,
        _ => bail!("err.disc_copy_no_files"),
    };
    let label = pvd.map(|(l, _)| l).unwrap_or_default();
    let base = if label.is_empty() { "disque".to_string() } else { label.clone() };
    let out = free_path(&crate::installed::default_dir(), &base, "iso");
    Ok(CopyInfo { label, bytes, sessions, out: out.to_string_lossy().into_owned() })
}

/// Copie le disque d'un lecteur dans une image ISO. `progress(pourcentage)`. Retourne la taille.
/// Disque gravé en une fois : copie exacte, secteur par secteur (un disque qui démarre reste démarrable).
/// Disque en plusieurs sessions (Linux) : image refaite par xorriso avec tout ce que montre la dernière
/// session. Un disque du commerce protégé contre la copie ne se lit pas : TAMGA le dit et s'arrête.
pub fn copy_to_iso(id: &str, out: &Path, progress: &dyn Fn(u32)) -> Result<u64> {
    use std::io::{Read, Seek, SeekFrom, Write};
    let d = find_drive(id).map_err(|_| anyhow!("err.disc_no_reader"))?;
    let info = copy_info(id)?;
    let parent = out.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    if !parent.is_dir() {
        bail!("err.disc_out_dir");
    }
    crate::vlog!("graveur", "copie de {} ({} octets, {} session(s)) → {}", d.id, info.bytes, info.sessions, out.display());
    let _ = std::fs::remove_file(out);
    if info.sessions > 1 && !cfg!(windows) {
        if crate::distro::which("xorriso").is_none() {
            bail!("err.disc_need_xorriso");
        }
        let mut c = Command::new("xorriso");
        c.args(["-abort_on", "FAILURE", "-indev", id, "-outdev"]).arg(format!("stdio:{}", out.display())).args(["-boot_image", "any", "keep", "-commit"]);
        run_lines(c, &mut |l| {
            if let Some((_, p)) = xorriso_write_percent(l) {
                progress(p.min(99));
            }
        })
        .map_err(|e| {
            let _ = std::fs::remove_file(out);
            anyhow!(xorriso_error(&e))
        })?;
        progress(100);
        return Ok(std::fs::metadata(out)?.len());
    }
    let dev = device_path(&d);
    let mut src = std::fs::File::open(&dev).map_err(|e| if e.kind() == std::io::ErrorKind::PermissionDenied { anyhow!("err.disc_no_access") } else { anyhow!("err.disc_copy_read: {e}") })?;
    let mut dst = std::fs::File::create(out).map_err(|_| anyhow!("err.disc_out_dir"))?;
    let total = info.bytes;
    let mut buf = vec![0u8; 64 * 2048];
    let mut done = 0u64;
    let mut last = u32::MAX;
    let fail = |out: &Path| {
        let _ = std::fs::remove_file(out);
        let rom = d.media.as_ref().is_some_and(|m| m.kind.ends_with("ROM"));
        anyhow!(if rom { "err.disc_protected" } else { "err.disc_copy_read" })
    };
    while done < total {
        let want = ((total - done) as usize).min(buf.len());
        // Un morceau illisible : relu par secteurs, quelques fois (rayure légère, lecteur lent).
        let mut got = false;
        for attempt in 0..3 {
            if src.seek(SeekFrom::Start(done)).is_err() {
                break;
            }
            if src.read_exact(&mut buf[..want]).is_ok() {
                got = true;
                break;
            }
            crate::vlog!("graveur", "lecture difficile à l'octet {done} (essai {})", attempt + 1);
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        if !got {
            drop(dst);
            return Err(fail(out));
        }
        dst.write_all(&buf[..want]).map_err(|e| {
            let _ = std::fs::remove_file(out);
            anyhow!("err.disc_copy_write: {e}")
        })?;
        done += want as u64;
        let p = (done * 100 / total.max(1)) as u32;
        if p != last {
            last = p;
            progress(p.min(99));
        }
    }
    dst.flush()?;
    drop(dst);
    progress(100);
    Ok(done)
}

/* ------------------------------------------------------------------ Windows : IMAPI2 */

/// Liste des graveurs avec IMAPI2 (JSON).
const DRIVES_PS1: &str = r#"
$ErrorActionPreference = 'Stop'
$names = @{0='?';1='CD-ROM';2='CD-R';3='CD-RW';4='DVD-ROM';5='DVD-RAM';6='DVD+R';7='DVD+RW';8='DVD+R DL';9='DVD-R';10='DVD-RW';11='DVD-R DL';12='?';13='DVD+RW DL';14='HD DVD-ROM';15='HD DVD-R';16='HD DVD-RAM';17='BD-ROM';18='BD-R';19='BD-RE'}
$out = @()
try { $dm = New-Object -ComObject IMAPI2.MsftDiscMaster2 } catch { '[]'; exit 0 }
foreach ($id in $dm) {
  $r = New-Object -ComObject IMAPI2.MsftDiscRecorder2
  $r.InitializeDiscRecorder($id)
  $d = [ordered]@{ id = $id; name = (($r.VendorId + ' ' + $r.ProductId) -replace '\s+', ' ').Trim(); place = (@($r.VolumePathNames) -join ' ').TrimEnd('\'); burner = $false; kind = ''; blank = $false; free = 0; total = 0; closed = $false; appendable = $false; protected = $false }
  try {
    $f = New-Object -ComObject IMAPI2.MsftDiscFormat2Data
    $d.burner = [bool]$f.IsRecorderSupported($r)
    $f.Recorder = $r
    $t = [int]$f.CurrentPhysicalMediaType
    $d.kind = $names[$t]
    $d.blank = [bool]$f.MediaHeuristicallyBlank
    $d.free = [long]$f.FreeSectorsOnMedia * 2048
    $d.total = [long]$f.TotalSectorsOnMedia * 2048
    $st = [int]$f.CurrentMediaStatus
    $d.closed = ($st -band 0x4000) -ne 0
    $d.appendable = ($st -band 0x4) -ne 0
    $d.protected = ($st -band 0x2000) -ne 0
  } catch { }
  $out += [pscustomobject]$d
}
ConvertTo-Json -InputObject @($out) -Compress
"#;

/// PowerShell sans fenêtre (aussi pour usb.rs).
#[cfg(windows)]
pub(crate) fn powershell_cmd(script: &str) -> Command {
    powershell(script)
}

fn powershell(script: &str) -> Command {
    let mut c = Command::new("powershell.exe");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // pas de fenêtre de console
    }
    c
}

/// JSON de DRIVES_PS1 → graveurs.
fn drives_from_json(text: &str) -> Vec<Drive> {
    let v: serde_json::Value = serde_json::from_str(text.trim()).unwrap_or(serde_json::Value::Null);
    let list = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(_) => vec![v],
        _ => vec![],
    };
    list.iter()
        .map(|d| {
            let s = |k: &str| d[k].as_str().unwrap_or_default().to_string();
            let kind = s("kind");
            let media = if kind.is_empty() || kind == "?" {
                None
            } else {
                let free = d["free"].as_u64();
                let b = |k: &str| d[k].as_bool().unwrap_or(false);
                let mut m = media_state(&kind, b("blank"), b("appendable"), b("closed"), free);
                if let Some(t) = d["total"].as_u64().filter(|t| *t > 0) {
                    if m.erasable {
                        m.capacity = Some(t);
                    }
                }
                if b("protected") {
                    m.writable = false;
                }
                Some(m)
            };
            Drive { id: s("id"), name: s("name"), place: s("place"), burner: d["burner"].as_bool().unwrap_or(false), media }
        })
        .collect()
}

fn windows_drives() -> Vec<Drive> {
    if !cfg!(windows) {
        return vec![];
    }
    match powershell(DRIVES_PS1).stdin(Stdio::null()).output() {
        Ok(o) => drives_from_json(&String::from_utf8_lossy(&o.stdout)),
        Err(_) => vec![],
    }
}

/// Gravure avec IMAPI2. Un petit programme C# (compilé par PowerShell, rien à installer) fait la gravure
/// dans un fil « MTA » pour recevoir l'avancement de Windows (DDiscFormat2DataEvents).
const BURN_PS1: &str = r#"
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Threading;

[ComImport, Guid("2735413C-7F64-5B0F-8F00-5D77AFBE261E"), InterfaceType(ComInterfaceType.InterfaceIsIDispatch)]
public interface DDiscFormat2DataEvents {
  [DispId(0x200)] void Update([In, MarshalAs(UnmanagedType.IDispatch)] object sender, [In, MarshalAs(UnmanagedType.IDispatch)] object progress);
}

[ClassInterface(ClassInterfaceType.None)]
public class TamgaSink : DDiscFormat2DataEvents {
  int last = -1;
  static object G(object o, string n) { return o.GetType().InvokeMember(n, BindingFlags.GetProperty, null, o, null); }
  public void Update(object sender, object progress) {
    try {
      int action = Convert.ToInt32(G(progress, "CurrentAction"));
      // IMAPI_FORMAT2_DATA_WRITE_ACTION : 4 écriture, 5 fermeture du disque, 6 terminé.
      if (action == 5) { Console.Error.WriteLine("TAMGA-STEP close"); return; }
      if (action != 4) return;
      long start = Convert.ToInt64(G(progress, "StartLba"));
      long count = Convert.ToInt64(G(progress, "SectorCount"));
      long lastLba = Convert.ToInt64(G(progress, "LastWrittenLba"));
      if (count <= 0) return;
      int pct = (int)((lastLba - start) * 100 / count);
      if (pct != last) { last = pct; Console.Error.WriteLine("TAMGA-PCT write " + pct); }
      TamgaBurn.Live(progress, lastLba - start);
    } catch { }
  }
}

[ComImport, Guid("2735413A-7F64-5B0F-8F00-5D77AFBE261E"), InterfaceType(ComInterfaceType.InterfaceIsIDispatch)]
public interface DDiscFormat2EraseEvents {
  [DispId(0x200)] void Update([In, MarshalAs(UnmanagedType.IDispatch)] object sender, int elapsedSeconds, int estimatedTotalSeconds);
}

[ClassInterface(ClassInterfaceType.None)]
public class TamgaEraseSink : DDiscFormat2EraseEvents {
  int last = -1;
  public void Update(object sender, int elapsed, int total) {
    if (total <= 0) return;
    int pct = Math.Min(99, elapsed * 100 / total);
    if (pct != last) { last = pct; Console.Error.WriteLine("TAMGA-PCT erase " + pct); }
  }
}

[ComImport, Guid("27354142-7F64-5B0F-8F00-5D77AFBE261E"), InterfaceType(ComInterfaceType.InterfaceIsIDispatch)]
public interface DDiscFormat2RawCDEvents {
  [DispId(0x200)] void Update([In, MarshalAs(UnmanagedType.IDispatch)] object sender, [In, MarshalAs(UnmanagedType.IDispatch)] object progress);
}

[ClassInterface(ClassInterfaceType.None)]
public class TamgaRawSink : DDiscFormat2RawCDEvents {
  int last = -1;
  static object G(object o, string n) { return o.GetType().InvokeMember(n, BindingFlags.GetProperty, null, o, null); }
  public void Update(object sender, object progress) {
    try {
      int action = Convert.ToInt32(G(progress, "CurrentAction"));
      // IMAPI_FORMAT2_RAW_CD_WRITE_ACTION : 2 écriture, 3 fin.
      if (action == 3) { Console.Error.WriteLine("TAMGA-STEP close"); return; }
      if (action != 2) return;
      long start = Convert.ToInt64(G(progress, "StartLba"));
      long count = Convert.ToInt64(G(progress, "SectorCount"));
      long lastLba = Convert.ToInt64(G(progress, "LastWrittenLba"));
      if (count <= 0) return;
      int pct = (int)((lastLba - start) * 100 / count);
      if (pct != last) { last = pct; Console.Error.WriteLine("TAMGA-PCT write " + pct); }
      TamgaBurn.Live(progress, lastLba - start);
    } catch { }
  }
}

public static class TamgaBurn {
  static int liveAt = 0;
  /// Le tampon de Windows (utilisé, total) et les secteurs écrits, deux fois par seconde au plus.
  public static void Live(object progress, long written) {
    int now = Environment.TickCount;
    if (liveAt != 0 && now - liveAt < 500) return;
    liveAt = now;
    try {
      long used = Convert.ToInt64(G(progress, "UsedSystemBuffer"));
      long total = Convert.ToInt64(G(progress, "TotalSystemBuffer"));
      Console.Error.WriteLine("TAMGA-LIVE " + used + " " + total + " " + written + " " + (uint)now);
    } catch { }
  }
  /// Vitesse choisie (secteurs par seconde ; 0 : la plus rapide).
  static void Speed(object f) {
    int v = 0;
    Int32.TryParse(Environment.GetEnvironmentVariable("TAMGA_SPEED"), out v);
    if (v > 0) { try { C(f, "SetWriteSpeed", v, false); } catch { } }
  }
  /// Disque gardé dans le graveur quand il doit être vérifié.
  static void Eject(object r) {
    if (Environment.GetEnvironmentVariable("TAMGA_NOEJECT") == "1") return;
    try { C(r, "EjectMedia"); } catch { }
  }
  [DllImport("shlwapi.dll", CharSet = CharSet.Unicode, PreserveSig = false)]
  static extern void SHCreateStreamOnFileEx(string file, uint mode, uint attr, bool create, IntPtr template, out IStream stream);
  static object G(object o, string n) { return o.GetType().InvokeMember(n, BindingFlags.GetProperty, null, o, null); }
  static void S(object o, string n, object v) { o.GetType().InvokeMember(n, BindingFlags.SetProperty, null, o, new object[] { v }); }
  static object C(object o, string n, params object[] a) { return o.GetType().InvokeMember(n, BindingFlags.InvokeMethod, null, o, a); }
  static object New(string progid) { return Activator.CreateInstance(Type.GetTypeFromProgID(progid)); }
  static object GI(object o, string n, object a) { return o.GetType().InvokeMember(n, BindingFlags.GetProperty, null, o, new object[] { a }); }

  /// Dossier ajouté sur le disque sous un nom donné (deux dossiers du même nom : « nom (2) »).
  static void AddFolder(object root, string path, string name) {
    if (System.IO.Path.GetFileName(path.TrimEnd('\\')) == name) { C(root, "AddTree", path, true); return; }
    C(root, "AddDirectory", name);
    object sub;
    try { sub = GI(root, "Item", name); } catch { sub = GI(root, "Item", "\\" + name); }
    C(sub, "AddTree", path, false);
  }

  public static void Run(string id, string label, string[] paths, string[] names, bool erase, string iso, bool append, bool close) {
    InThread(() => Burn(id, label, paths, names, erase, iso, append, close));
  }

  /// Efface un disque réinscriptible (rapide, ou complet), puis l'éjecte.
  public static void EraseOnly(string id, bool full) {
    InThread(() => {
      object r = New("IMAPI2.MsftDiscRecorder2");
      C(r, "InitializeDiscRecorder", id);
      Erase(r, full);
      try { C(r, "EjectMedia"); } catch { }
    });
  }

  /// Efface avec IMAPI2 ; faux si Windows ne sait pas effacer ce disque (DVD+RW, BD-RE : réécrits sur place).
  static bool Erase(object r, bool full) {
    object e = New("IMAPI2.MsftDiscFormat2Erase");
    S(e, "Recorder", r);
    if (!(bool)C(e, "IsCurrentMediaSupported", r)) return false;
    Console.Error.WriteLine("TAMGA-STEP erase");
    S(e, "ClientName", "TAMGA");
    S(e, "FullErase", full);
    int cookie = 0;
    IConnectionPoint cp = null;
    try {
      IConnectionPointContainer cpc = (IConnectionPointContainer)e;
      Guid g = typeof(DDiscFormat2EraseEvents).GUID;
      cpc.FindConnectionPoint(ref g, out cp);
      cp.Advise(new TamgaEraseSink(), out cookie);
    } catch { cp = null; }
    C(e, "EraseMedia");
    if (cp != null) { try { cp.Unadvise(cookie); } catch { } }
    return true;
  }

  /// CD audio gravé d'un coup (« disc at once ») : une piste par fichier de sons (2352 octets par secteur).
  public static void Raw(string id, string[] tracks, bool erase) {
    InThread(() => {
      object r = New("IMAPI2.MsftDiscRecorder2");
      C(r, "InitializeDiscRecorder", id);
      if (erase) Erase(r, false);
      object f = New("IMAPI2.MsftDiscFormat2RawCD");
      S(f, "Recorder", r);
      S(f, "ClientName", "TAMGA");
      // Genre de secteur que le graveur accepte : 2 (sous-canal calculé), sinon 3 (brut), sinon 1 (P et Q).
      int type = 2;
      try {
        bool t1 = false, t2 = false, t3 = false;
        foreach (object o in (System.Collections.IEnumerable)G(f, "SupportedSectorTypes")) {
          int v = Convert.ToInt32(o);
          if (v == 1) t1 = true; else if (v == 2) t2 = true; else if (v == 3) t3 = true;
        }
        type = t2 ? 2 : t3 ? 3 : t1 ? 1 : 2;
      } catch { }
      object image = RawImage(tracks, type);
      S(f, "RequestedSectorType", type);
      Speed(f);
      C(f, "PrepareMedia");
      int cookie = 0;
      IConnectionPoint cp = null;
      try {
        IConnectionPointContainer cpc = (IConnectionPointContainer)f;
        Guid g = typeof(DDiscFormat2RawCDEvents).GUID;
        cpc.FindConnectionPoint(ref g, out cp);
        cp.Advise(new TamgaRawSink(), out cookie);
      } catch { cp = null; }
      Console.Error.WriteLine("TAMGA-STEP write");
      try {
        C(f, "WriteMedia", image);
      } finally {
        if (cp != null) { try { cp.Unadvise(cookie); } catch { } }
        try { C(f, "ReleaseMedia"); } catch { }
      }
      Console.Error.WriteLine("TAMGA-STEP close");
      Eject(r);
    });
  }

  /// Image d'un CD audio faite par IMAPI2 à partir des fichiers de sons.
  static object RawImage(string[] tracks, int type) {
    object c = New("IMAPI2.MsftRawCDImageCreator");
    S(c, "ResultingImageType", type);
    // Sans trou de 2 secondes ajouté par Windows : les silences voulus sont déjà dans les fichiers.
    S(c, "DisableGaplessAudio", false);
    foreach (string t in tracks) {
      IStream st;
      SHCreateStreamOnFileEx(t, 0x20 /* STGM_SHARE_DENY_WRITE */, 0, false, IntPtr.Zero, out st);
      C(c, "AddTrack", 0 /* IMAPI_CD_SECTOR_AUDIO */, st);
    }
    return C(c, "CreateResultImage");
  }

  /// Essai sans graveur : taille de l'image d'un CD audio faite par IMAPI2.
  public static void RawImageSize(string[] tracks) {
    InThread(() => {
      object img = RawImage(tracks, 2);
      System.Runtime.InteropServices.ComTypes.STATSTG st;
      ((IStream)img).Stat(out st, 1);
      Console.WriteLine("TAMGA-RAWSIZE " + st.cbSize);
    });
  }

  static void InThread(Action a) {
    Exception err = null;
    Thread t = new Thread(() => { try { a(); } catch (Exception e) { err = e; } });
    t.SetApartmentState(ApartmentState.MTA);
    t.Start();
    t.Join();
    if (err != null) {
      Exception e = err is TargetInvocationException && err.InnerException != null ? err.InnerException : err;
      Console.Error.WriteLine("TAMGA-ERR 0x" + e.HResult.ToString("X8") + " " + e.Message);
      throw e;
    }
  }

  static void Burn(string id, string label, string[] paths, string[] names, bool erase, string iso, bool append, bool close) {
    object r = New("IMAPI2.MsftDiscRecorder2");
    C(r, "InitializeDiscRecorder", id);
    bool overwrite = erase && !Erase(r, false);
    object f = New("IMAPI2.MsftDiscFormat2Data");
    S(f, "Recorder", r);
    S(f, "ClientName", "TAMGA");
    // Clôturé : plus rien ne pourra être ajouté ; sinon le disque reste ouvert.
    S(f, "ForceMediaToBeClosed", close);
    // Disque réécrit sur place (DVD+RW, BD-RE, DVD-RAM) : l'ancien contenu est remplacé.
    if (overwrite) S(f, "ForceOverwrite", true);
    Speed(f);
    object stream;
    if (!String.IsNullOrEmpty(iso)) {
      // Image ISO gravée telle quelle.
      IStream st;
      SHCreateStreamOnFileEx(iso, 0x20 /* STGM_SHARE_DENY_WRITE */, 0, false, IntPtr.Zero, out st);
      stream = st;
    } else {
      object fsi = New("IMAPI2FS.MsftFileSystemImage");
      if (append) {
        // Disque resté ouvert : ce qu'il contient est repris, les nouveaux fichiers s'y ajoutent.
        S(fsi, "MultisessionInterfaces", G(f, "MultisessionInterfaces"));
        C(fsi, "ImportFileSystem");
      } else {
        C(fsi, "ChooseImageDefaults", r);
      }
      S(fsi, "VolumeName", label);
      object root = G(fsi, "Root");
      for (int i = 0; i < paths.Length; i++) {
        if (System.IO.Directory.Exists(paths[i])) {
          AddFolder(root, paths[i], names[i]);
        } else {
          IStream st;
          SHCreateStreamOnFileEx(paths[i], 0x20 /* STGM_SHARE_DENY_WRITE */, 0, false, IntPtr.Zero, out st);
          C(root, "AddFile", names[i], st);
        }
      }
      object res = C(fsi, "CreateResultImage");
      stream = G(res, "ImageStream");
    }
    int cookie = 0;
    IConnectionPoint cp = null;
    try {
      IConnectionPointContainer cpc = (IConnectionPointContainer)f;
      Guid g = typeof(DDiscFormat2DataEvents).GUID;
      cpc.FindConnectionPoint(ref g, out cp);
      cp.Advise(new TamgaSink(), out cookie);
    } catch { cp = null; }
    Console.Error.WriteLine("TAMGA-STEP write");
    C(f, "Write", stream);
    if (cp != null) { try { cp.Unadvise(cookie); } catch { } }
    Console.Error.WriteLine("TAMGA-STEP close");
    Eject(r);
  }
}
'@
$paths = @($env:TAMGA_PATHS -split "`n" | Where-Object { $_ -ne '' })
$names = @($env:TAMGA_NAMES -split "`n" | Where-Object { $_ -ne '' })
$tracks = @($env:TAMGA_TRACKS -split "`n" | Where-Object { $_ -ne '' })
if ($env:TAMGA_MODE -eq 'erase') { [TamgaBurn]::EraseOnly($env:TAMGA_DRIVE, $env:TAMGA_FULL -eq '1') }
elseif ($env:TAMGA_MODE -eq 'raw') { [TamgaBurn]::Raw($env:TAMGA_DRIVE, $tracks, $env:TAMGA_ERASE -eq '1') }
elseif ($env:TAMGA_MODE -eq 'rawimage') { [TamgaBurn]::RawImageSize($tracks) }
else { [TamgaBurn]::Run($env:TAMGA_DRIVE, $env:TAMGA_LABEL, $paths, $names, $env:TAMGA_ERASE -eq '1', [string]$env:TAMGA_ISO, $env:TAMGA_WAY -eq 'append', $env:TAMGA_CLOSE -ne '0') }
"#;

/// Ce que contient une image à graver ou à convertir (.iso, ou image d'un autre programme).
pub fn image_info(path: &Path) -> Result<crate::discimg::Info> {
    image_info_with(path, None)
}

/// Comme `image_info` ; `password` : pour une image protégée (ISZ).
pub fn image_info_with(path: &Path, password: Option<&str>) -> Result<crate::discimg::Info> {
    if !path.is_file() {
        bail!("err.disc_missing_file: {}", path.display());
    }
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // Un .bin, .img ou .mdf décrit par un .cue, .ccd ou .mds à côté passe par sa description.
    let other = crate::discimg::is_image_ext(&ext) || crate::discimg::is_other_image(path);
    if !other && is_disc_image(path) {
        let bytes = std::fs::metadata(path)?.len();
        let label = read_pvd(&path.to_string_lossy()).map(|(l, _)| l).unwrap_or_default();
        return Ok(crate::discimg::Info { format: "iso".into(), tracks: 1, audio: 0, data: 1, iso: true, raw: false, windows: true, sessions: 1, bytes, seconds: 0, label, fits: fits(bytes) });
    }
    if !other {
        bail!("err.disc_not_iso");
    }
    Ok(crate::discimg::read_with(path, password)?.info())
}

/// Problème pour graver secteur par secteur (CD audio, Vidéo CD…) : il faut un CD vierge, ou un CD-RW
/// effacé.
pub fn raw_problem(m: Option<&Media>, sectors: u64, erase: bool) -> Option<&'static str> {
    let m = m?;
    if m.family != "cd" {
        return Some(if m.blank || m.erasable || m.appendable { "err.discimg_needs_cd" } else { "err.disc_no_media" });
    }
    iso_problem(Some(m), sectors * 2048, erase)
}

/// Grave une image : .iso telle quelle ; image d'un autre programme (.cue, .nrg, .ccd, .toc) : disque de
/// fichiers gravé comme un .iso (préparé dans le cache), le reste secteur par secteur sur un CD (cdrdao
/// sous Linux, IMAPI2 sous Windows pour la musique). `progress(étape, %)`, étapes : prepare, erase,
/// write, close.
pub fn burn_image(id: &str, path: &Path, erase: bool, close: bool, progress: &dyn Fn(&str, u32)) -> Result<()> {
    burn_image_with(id, path, None, erase, close, progress)
}

/// Comme `burn_image` ; `password` : pour une image protégée (ISZ).
pub fn burn_image_with(id: &str, path: &Path, password: Option<&str>, erase: bool, close: bool, progress: &dyn Fn(&str, u32)) -> Result<()> {
    let info = image_info_with(path, password)?;
    if info.format == "iso" {
        return burn_iso(id, path, erase, close, progress);
    }
    let layout = crate::discimg::read_with(path, password)?;
    if layout.sessions() > 1 {
        bail!("err.discimg_sessions");
    }
    crate::vlog!("graveur", "image {} : {:?}", path.display(), info);
    if layout.iso_sure() || (cfg!(windows) && layout.iso_able()) {
        // Disque de fichiers : préparé en .iso dans le cache, puis gravé comme un .iso.
        let base = dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("tamga");
        std::fs::create_dir_all(&base)?;
        let dir = tempfile::Builder::new().prefix("gravure-").tempdir_in(base)?;
        let iso = dir.path().join("image.iso");
        progress("prepare", 0);
        crate::discimg::write_iso(&layout, &iso, &|p| progress("prepare", p)).map_err(|e| if e.to_string() == "err.discimg_form2" { anyhow!("err.discimg_windows_raw") } else { e })?;
        return burn_iso(id, &iso, erase, close, progress);
    }
    if cfg!(windows) {
        return burn_raw_windows(id, &layout, erase, progress);
    }
    burn_raw_cdrdao(id, &layout, erase, None, progress)
}

/// CD audio (audiocd.rs) : le disque convient-il ? (un CD vierge, ou réinscriptible à effacer, assez grand)
pub fn audio_check(id: &str, sectors: u64, erase: bool) -> Result<()> {
    let media = if cfg!(windows) {
        windows_drives().into_iter().find(|d| d.id == id).ok_or_else(|| anyhow!("err.disc_no_drive"))?.media
    } else {
        probe(id)?
    };
    if let Some(k) = raw_problem(media.as_ref(), sectors, erase) {
        bail!("{k}");
    }
    Ok(())
}

/// Grave un CD audio fait par audiocd.rs (Linux : cdrdao, avec le CD-TEXT ; Windows : IMAPI2).
pub fn burn_audio(id: &str, layout: &crate::discimg::Layout, cdtext: Option<&crate::audiocd::CdText>, erase: bool, progress: &dyn Fn(&str, u32)) -> Result<()> {
    if cfg!(windows) {
        return burn_raw_windows(id, layout, erase, progress);
    }
    burn_raw_cdrdao(id, layout, erase, cdtext, progress)
}

/// Erreur de cdrdao → clé de message.
fn cdrdao_error(text: &str) -> String {
    let t = text.to_lowercase();
    let key = if t.contains("permission denied") || t.contains("cannot open") {
        "err.disc_no_access"
    } else if t.contains("not empty") || t.contains("not blank") || t.contains("is not appendable") {
        "err.disc_not_blank"
    } else if t.contains("no disk") || t.contains("medium not present") || t.contains("unit not ready") {
        "err.disc_no_media"
    } else if t.contains("capacity") || t.contains("not enough space") || t.contains("too large") {
        "err.disc_too_big"
    } else {
        "err.disc_burn_failed"
    };
    format!("{key}: {}", text.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n"))
}

/// Linux : gravure secteur par secteur avec cdrdao (« disc at once »). Le disque est toujours clôturé.
fn burn_raw_cdrdao(id: &str, layout: &crate::discimg::Layout, erase: bool, cdtext: Option<&crate::audiocd::CdText>, progress: &dyn Fn(&str, u32)) -> Result<()> {
    if crate::distro::which("cdrdao").is_none() {
        bail!("err.disc_need_cdrdao");
    }
    let media = probe(id)?;
    if let Some(k) = raw_problem(media.as_ref(), layout.sectors(), erase) {
        bail!("{k}");
    }
    sim_check(media.as_ref(), erase)?;
    progress("prepare", 0);
    let prepared = crate::discimg::prepare_cdrdao(layout)?;
    if let Some(t) = cdtext {
        let toc = crate::audiocd::add_cdtext(&std::fs::read_to_string(&prepared.toc)?, t);
        std::fs::write(&prepared.toc, toc)?;
    }
    progress("prepare", 100);
    if erase && !media.as_ref().is_some_and(|m| m.blank) {
        let mut c = Command::new("xorriso");
        c.args(["-abort_on", "FAILURE", "-outdev", id, "-blank", "as_needed"]);
        run_lines(c, &mut |l| {
            if let Some((_, p)) = xorriso_write_percent(l) {
                progress("erase", p.min(99));
            }
        })
        .map_err(|e| anyhow!(xorriso_error(&e)))?;
        progress("erase", 100);
    }
    let o = options();
    let mut c = Command::new("cdrdao");
    c.args(["write", "--device", id, "-n", "-v", "1"]);
    // Après un essai, le disque reste : la vraie gravure suit.
    if !o.simulate {
        c.arg("--eject");
    }
    if let Some(k) = o.speed {
        c.arg("--speed").arg(((k as f32 / 176.4).round() as u32).max(1).to_string());
    }
    if o.simulate {
        c.arg("--simulate");
    }
    if prepared.swap {
        c.arg("--swap");
    }
    c.arg(&prepared.toc);
    progress("write", 0);
    run_lines(c, &mut |l| {
        report_live(l, progress);
        if let Some(p) = crate::discimg::cdrdao_percent(l) {
            progress("write", p);
        } else if l.contains("Writing lead-out") || l.contains("Flushing cache") {
            progress("close", 0);
        }
    })
    .map_err(|e| anyhow!(cdrdao_error(&e)))?;
    progress("close", 100);
    Ok(())
}

/// Windows : CD audio gravé d'un coup avec IMAPI2 (MsftRawCDImageCreator, MsftDiscFormat2RawCD).
/// Windows ne sait pas graver ainsi les pistes de données : ces images sont refusées clairement.
fn burn_raw_windows(id: &str, layout: &crate::discimg::Layout, erase: bool, progress: &dyn Fn(&str, u32)) -> Result<()> {
    let drive = windows_drives().into_iter().find(|d| d.id == id).ok_or_else(|| anyhow!("err.disc_no_drive"))?;
    if let Some(k) = raw_problem(drive.media.as_ref(), layout.sectors(), erase) {
        bail!("{k}");
    }
    progress("prepare", 0);
    let prepared = crate::discimg::prepare_windows_audio(layout)?;
    progress("prepare", 100);
    let tracks: Vec<String> = prepared.tracks.iter().map(|p| canonical(p).unwrap_or_else(|| p.clone()).to_string_lossy().into_owned()).collect();
    let mut c = powershell(BURN_PS1);
    c.env("TAMGA_MODE", "raw")
        .env("TAMGA_DRIVE", id)
        .env("TAMGA_TRACKS", tracks.join("\n"))
        .env("TAMGA_ERASE", if erase && !drive.media.as_ref().is_some_and(|m| m.blank) { "1" } else { "0" });
    let o = options();
    if o.simulate {
        bail!("err.disc_sim_windows");
    }
    #[cfg(windows)]
    imapi_options(&mut c, &o);
    let _ = o;
    run_imapi(c, "cd", progress)
}

/// Code d'erreur IMAPI2 → clé de message.
fn imapi_error(text: &str) -> String {
    let t = text.to_uppercase();
    let key = if t.contains("0XC0AAB121") || t.contains("0XC0AA0204") {
        "err.disc_too_big"
    } else if t.contains("0XC0AA0202") {
        "err.disc_no_media"
    } else if t.contains("0XC0AA0203") || t.contains("0XC0AA0205") || t.contains("0XC0AA0206") {
        "err.disc_not_blank"
    } else if t.contains("0XC0AA0210") {
        "err.disc_busy"
    } else {
        "err.disc_burn_failed"
    };
    format!("{key}: {}", text.lines().rev().take(12).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n"))
}

fn burn_data_windows(id: &str, items: &[PathBuf], label: &str, way: Way, close: bool, progress: &dyn Fn(&str, u32)) -> Result<()> {
    let drive = windows_drives().into_iter().find(|d| d.id == id).ok_or_else(|| anyhow!("err.disc_no_drive"))?;
    let (bytes, _) = items_size(items);
    if let Some(k) = burn_problem(drive.media.as_ref(), bytes, way) {
        bail!("{k}");
    }
    let blank = drive.media.as_ref().is_some_and(|m| m.blank);
    let erase = way == Way::Erase && !blank;
    let names = disc_names(items);
    let paths: Vec<String> = names.iter().map(|(p, _)| canonical(p).unwrap_or_else(|| p.clone()).to_string_lossy().into_owned()).collect();
    let mut c = powershell(BURN_PS1);
    c.env("TAMGA_DRIVE", id)
        .env("TAMGA_LABEL", label)
        .env("TAMGA_PATHS", paths.join("\n"))
        .env("TAMGA_NAMES", names.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>().join("\n"))
        .env("TAMGA_WAY", if way == Way::Append && !blank { "append" } else { "new" })
        .env("TAMGA_CLOSE", if close { "1" } else { "0" })
        .env("TAMGA_ERASE", if erase { "1" } else { "0" });
    let o = options();
    #[cfg(windows)]
    imapi_options(&mut c, &o);
    run_imapi(c, drive.media.as_ref().map(|m| m.family.as_str()).unwrap_or("cd"), progress)?;
    #[cfg(windows)]
    if o.verify {
        let r = verify_windows(id, &drive.place, &names, progress);
        eject_windows(id);
        r?;
    }
    let _ = o;
    Ok(())
}

/// Lance le programme de gravure IMAPI2 et suit son avancement. `family` : cd, dvd, bd (pour la vitesse).
fn run_imapi(c: Command, family: &str, progress: &dyn Fn(&str, u32)) -> Result<()> {
    // Vitesse réelle : secteurs écrits entre deux nouvelles.
    let last: std::cell::Cell<Option<(u64, u64)>> = std::cell::Cell::new(None);
    let one = one_x(family);
    run_lines(c, &mut |l| {
        let l = l.trim();
        if let Some(rest) = l.strip_prefix("TAMGA-LIVE ") {
            // « utilisé total secteurs millisecondes »
            let v: Vec<u64> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
            if v.len() == 4 {
                let fifo = (v[1] > 0).then(|| (v[0] * 100 / v[1]) as u32);
                let speed = match last.get() {
                    Some((s, t)) if v[3] > t + 500 && v[2] >= s => Some(((v[2] - s) as f32 * 2.048 * 1000.0 / (v[3] - t) as f32) / one),
                    _ => None,
                };
                if last.get().is_none_or(|(_, t)| v[3] > t + 500) {
                    last.set(Some((v[2], v[3])));
                }
                progress(&live_stage(fifo, None, speed), 0);
            }
        } else if let Some(rest) = l.strip_prefix("TAMGA-PCT ") {
            let mut it = rest.split_whitespace();
            if let (Some(stage), Some(p)) = (it.next(), it.next().and_then(|p| p.parse::<u32>().ok())) {
                progress(if stage == "write" { "write" } else { "erase" }, p.min(99));
            }
        } else if let Some(stage) = l.strip_prefix("TAMGA-STEP ") {
            progress(match stage { "erase" => "erase", "close" => "close", _ => "write" }, if stage == "close" { 100 } else { 0 });
        }
    })
    .map_err(|e| anyhow!(imapi_error(&e)))?;
    progress("close", 100);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels() {
        assert_eq!(label_for("Mes photos 2024"), "MES_PHOTOS_2024");
        assert_eq!(label_for("Été à Metz — vacances"), "ETE_A_METZ_VACANCES");
        assert_eq!(label_for("Türkçe şarkılar"), "TURKCE_SARKILAR");
        assert_eq!(label_for("___"), "TAMGA");
        assert_eq!(label_for("a").len(), 1);
        assert!(label_for(&"x".repeat(80)).len() <= 32);
        assert_eq!(label_for("debian-13.2.0-amd64-netinst"), "DEBIAN_13_2_0_AMD64_NETINST");
    }

    #[test]
    fn fill_bar() {
        let dvd = Media { kind: "DVD+R".into(), family: "dvd".into(), blank: true, erasable: false, writable: true, appendable: false, closed: false, free: Some(4_700_372_992), capacity: Some(4_700_372_992) };
        let (need, room) = fill(Some(&dvd), 2_000_000_000, Way::New).unwrap();
        assert_eq!(room, 4_700_372_992);
        assert!(need > 2_000_000_000 && need < 2_050_000_000);
        assert!(fill(None, 1, Way::New).is_none());
        let closed = Media { blank: false, writable: false, closed: true, free: None, ..dvd.clone() };
        assert!(fill(Some(&closed), 1, Way::New).is_none());
    }

    #[test]
    fn media_sizes() {
        assert_eq!(fits(100 * 1024 * 1024), Some("cd"));
        assert_eq!(fits(1_000_000_000), Some("dvd"));
        assert_eq!(fits(6_000_000_000), Some("dvd_dl"));
        assert_eq!(fits(20_000_000_000), Some("bd"));
        assert_eq!(fits(40_000_000_000), Some("bd_dl"));
        assert_eq!(fits(90_000_000_000), Some("bd_xl"));
        assert_eq!(fits(200_000_000_000), None);
    }

    #[test]
    fn progress_lines() {
        assert_eq!(xorriso_percent("xorriso : UPDATE :  18.86% done"), Some(18));
        assert_eq!(xorriso_percent("xorriso : UPDATE :  100.00% done, estimate finish Sun Dec 27"), Some(100));
        assert_eq!(xorriso_percent("xorriso : UPDATE :       3 files added in 1 seconds"), None);
    }

    #[test]
    fn folder_and_names() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("Mes photos");
        std::fs::create_dir_all(src.join("sous")).unwrap();
        std::fs::write(src.join("a.txt"), b"bonjour").unwrap();
        std::fs::write(src.join("sous/b.bin"), vec![7u8; 5000]).unwrap();
        let i = folder_info(&src).unwrap();
        assert_eq!((i.files, i.bytes), (2, 5007));
        assert_eq!(i.label, "MES_PHOTOS");
        assert_eq!(i.fits.as_deref(), Some("cd"));
        assert!(i.out.ends_with("Mes photos.iso"));
        std::fs::write(d.path().join("Mes photos.iso"), b"x").unwrap();
        assert!(folder_info(&src).unwrap().out.ends_with("Mes photos (2).iso"));
        // L'image dans le dossier copié : refusée.
        assert_eq!(make_iso(&src, &src.join("x.iso"), "X", &|_| {}).unwrap_err().to_string(), "err.disc_out_inside");
        let vide = d.path().join("vide");
        std::fs::create_dir(&vide).unwrap();
        assert_eq!(folder_info(&vide).unwrap_err().to_string(), "err.disc_empty");
    }

    #[test]
    fn drive_props() {
        let props = "ID_CDROM=1\nID_CDROM_CD_R=1\nID_CDROM_DVD_PLUS_RW=1\nID_VENDOR=ASUS\nID_MODEL=DRW-24D5MT\nID_CDROM_MEDIA=1\nID_CDROM_MEDIA_DVD_PLUS_R=1\nID_CDROM_MEDIA_STATE=blank\n";
        let d = drive_from_udev("/dev/sr0", props);
        assert_eq!(d.name, "ASUS DRW-24D5MT");
        assert!(d.burner);
        let m = d.media.unwrap();
        assert_eq!((m.kind.as_str(), m.family.as_str(), m.blank, m.erasable, m.writable), ("DVD+R", "dvd", true, false, true));
        let d = drive_from_udev("/dev/sr1", "ID_CDROM=1\nID_CDROM_DVD=1\nID_VENDOR=HL-DT-ST\nID_MODEL=DVD-ROM_DH16NS10\nID_CDROM_MEDIA=1\nID_CDROM_MEDIA_DVD=1\nID_CDROM_MEDIA_STATE=complete\n");
        assert!(!d.burner);
        assert_eq!(d.name, "HL-DT-ST DVD-ROM DH16NS10");
        let m = d.media.unwrap();
        assert_eq!((m.kind.as_str(), m.writable), ("DVD-ROM", false));
        assert_eq!(burn_problem(Some(&m), 10, Way::Erase), Some("err.disc_rom"));
        let d = drive_from_udev("/dev/sr0", "ID_CDROM=1\nID_CDROM_CD_RW=1\nID_CDROM_MEDIA=1\nID_CDROM_MEDIA_CD_RW=1\nID_CDROM_MEDIA_STATE=complete\n");
        let m = d.media.unwrap();
        assert!(m.erasable && m.writable && !m.blank);
        assert_eq!(burn_problem(Some(&m), 10, Way::New), Some("err.disc_not_blank"));
        assert_eq!(burn_problem(Some(&m), 10, Way::Erase), None);
        assert_eq!(burn_problem(Some(&m), 800_000_000, Way::Erase), Some("err.disc_too_big"));
        // CD-RW clôturé : on ne peut plus y ajouter, seulement l'effacer.
        assert!(m.closed && !m.appendable);
        assert_eq!(burn_problem(Some(&m), 10, Way::Append), Some("err.disc_not_blank"));
        // DVD-R resté ouvert : on y ajoute ; DVD-R clôturé : plein.
        let open = drive_from_udev("/dev/sr0", "ID_CDROM=1\nID_CDROM_DVD_R=1\nID_CDROM_MEDIA=1\nID_CDROM_MEDIA_DVD_R=1\nID_CDROM_MEDIA_STATE=appendable\n").media.unwrap();
        assert!(open.appendable && open.writable && !open.erasable);
        assert_eq!(burn_problem(Some(&open), 10, Way::New), Some("err.disc_appendable"));
        assert_eq!(burn_problem(Some(&open), 10, Way::Append), None);
        assert_eq!(burn_problem(Some(&open), 10, Way::Erase), Some("err.disc_appendable"));
        let shut = drive_from_udev("/dev/sr0", "ID_CDROM=1\nID_CDROM_DVD_R=1\nID_CDROM_MEDIA=1\nID_CDROM_MEDIA_DVD_R=1\nID_CDROM_MEDIA_STATE=complete\n").media.unwrap();
        assert!(shut.closed && !shut.writable);
        assert_eq!(burn_problem(Some(&shut), 10, Way::Append), Some("err.disc_full"));
        assert_eq!(iso_problem(Some(&open), 10, false), Some("err.disc_iso_blank"));
        assert_eq!(drive_from_udev("/dev/sr0", "ID_CDROM=1\nID_CDROM_BD_RE=1\n").media, None);
        assert_eq!(burn_problem(None, 1, Way::New), Some("err.disc_no_media"));
        // Effacer : seulement un disque réinscriptible qui n'est pas vide.
        assert_eq!(erase_problem(None), Some("err.disc_no_media"));
        assert_eq!(erase_problem(Some(&media_from("DVD-R", false, None))), Some("err.disc_not_rw"));
        assert_eq!(erase_problem(Some(&media_from("CD-RW", true, None))), Some("err.disc_already_blank"));
        assert_eq!(erase_problem(Some(&media_from("BD-RE", false, None))), None);
    }

    #[test]
    fn xorriso_media() {
        let blank = "Drive current: -outdev '/dev/sr0'\nMedia current: DVD-R sequential recording\nMedia status : is blank\nMedia summary: 0 sessions, 0 data blocks, 0 data, 4489m free\n";
        let m = media_from_xorriso(blank).unwrap();
        assert_eq!((m.kind.as_str(), m.blank, m.writable), ("DVD-R", true, true));
        assert_eq!(m.free, Some(4489 * 1024 * 1024));
        let closed = "Media current: CD-R\nMedia status : is written , is closed\nMedia summary: 1 session, 1000 data blocks, 2000k data, 0 free\n";
        let m = media_from_xorriso(closed).unwrap();
        assert!(!m.writable);
        assert_eq!(burn_problem(Some(&m), 1, Way::Erase), Some("err.disc_full"));
        let open = media_from_xorriso("Media current: DVD+R\nMedia status : is written , is appendable\nMedia summary: 1 session, 10 data blocks, 20k data, 4000m free\n").unwrap();
        assert!(open.appendable && !open.closed);
        assert_eq!(burn_problem(Some(&open), 1, Way::Append), None);
        assert_eq!(media_from_xorriso("Media current: BD-R sequential recording\nMedia status : is blank\n").unwrap().family, "bd");
        assert_eq!(media_from_xorriso("Media current: DVD+R/DL\nMedia status : is blank\n").unwrap().kind, "DVD+R DL");
        assert_eq!(media_from_xorriso("Media current: is not present\n"), None);
        let f = media_from_xorriso("Media current: stdio file, overwriteable\nMedia status : is written , is appendable\nMedia summary: 1 session, 1497 data blocks, 2994k data, 6232m free\n").unwrap();
        assert!(f.erasable && f.writable && !f.blank);
    }

    #[test]
    fn burn_progress_and_names() {
        assert_eq!(xorriso_write_percent("xorriso : UPDATE : Writing:      93648s   63.8%   fifo  84%  buf  50%  285.3xD"), Some(("write", 63)));
        assert_eq!(xorriso_write_percent("xorriso : UPDATE : Blanking  ( 12.3% done in 5 seconds )"), Some(("erase", 12)));
        assert_eq!(xorriso_write_percent("Added to ISO image"), None);
        assert_eq!(xorriso_mb_percent("xorriso : UPDATE :    6 of   57 MB written (fifo  0%) [buf  50%]"), Some(10));
        assert_eq!(xorriso_mb_percent("xorriso : UPDATE :   57 of   57 MB written"), Some(100));
        assert_eq!(xorriso_mb_percent("Beginning to write data track."), None);
        // Commande : nouveau disque clôturé ; ajout laissé ouvert.
        let s = |a: Vec<std::ffi::OsString>| a.iter().map(|x| x.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
        let new = s(xorriso_burn_args("/dev/sr0", &[PathBuf::from("/a/photos")], "X", Way::New, true, true));
        assert!(new.contains("-outdev /dev/sr0 -blank as_needed") && new.ends_with("-close on -commit_eject all") && new.contains("-map /a/photos /photos"), "{new}");
        let add = s(xorriso_burn_args("/dev/sr0", &[PathBuf::from("/a/x.txt")], "X", Way::Append, false, false));
        assert!(add.contains("-dev /dev/sr0") && !add.contains("-blank") && add.contains("-close off"), "{add}");
        let n = disc_names(&[PathBuf::from("/a/photos"), PathBuf::from("/b/photos"), PathBuf::from("/c/x.txt"), PathBuf::from("/d/X.txt")]);
        let names: Vec<&str> = n.iter().map(|(_, s)| s.as_str()).collect();
        assert_eq!(names, vec!["photos", "photos (2)", "x.txt", "X (2).txt"]);
        assert!(xorriso_error("xorriso : FAILURE : Image size 9999999s exceeds free space on media 2295104s").starts_with("err.disc_too_big"));
        assert!(imapi_error("TAMGA-ERR 0xC0AA0202 No media").starts_with("err.disc_no_media"));
        let w = drives_from_json(r#"[{"id":"\\\\?\\scsi#cdrom","name":"ASUS DRW","place":"E:","burner":true,"kind":"DVD-R","blank":true,"free":4700372992,"total":4700372992,"closed":false},{"id":"x","name":"Lecteur","place":"F:","burner":false,"kind":"","blank":false,"free":0,"total":0,"closed":false}]"#);
        assert_eq!(w.len(), 2);
        assert_eq!(w[0].media.as_ref().unwrap().free, Some(4_700_372_992));
        assert!(w[1].media.is_none());
        assert_eq!(drives_from_json("").len(), 0);
        // Graveur proposé : celui qui a un disque vierge.
        let mk = |id: &str, kind: Option<&str>, blank: bool| Drive { id: id.into(), name: id.into(), place: id.into(), burner: true, media: kind.map(|k| media_from(k, blank, Some(4_000_000_000))) };
        let list = vec![mk("a", None, false), mk("b", Some("DVD+RW"), false), mk("c", Some("DVD-R"), true)];
        assert_eq!(pick_drive(&list, 1000, Some("a")).unwrap().id, "c");
        assert_eq!(pick_drive(&list[..2], 1000, Some("a")).unwrap().id, "b");
        assert_eq!(pick_drive(&list[..1], 1000, Some("a")).unwrap().id, "a");
        assert!(pick_drive(&[], 1, None).is_none());
    }

    /// Avec xorriso (Linux) : gravure sur un « disque » fichier, puis gravure refusée (disque non vide),
    /// puis acceptée en effaçant.
    #[test]
    fn burn_to_test_file() {
        if cfg!(windows) || crate::distro::which("xorriso").is_none() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let img = d.path().join("disque.img");
        std::fs::File::create(&img).unwrap().set_len(50 * 1024 * 1024).unwrap();
        let id = format!("stdio:{}", img.display());
        let src = d.path().join("Photos");
        std::fs::create_dir(&src).unwrap();
        std::fs::write(src.join("a.txt"), b"bonjour").unwrap();
        let f = d.path().join("note.txt");
        std::fs::write(&f, b"note").unwrap();
        let m = probe(&id).unwrap().unwrap();
        assert!(m.blank && m.writable, "{m:?}");
        let seen = std::sync::Mutex::new(Vec::new());
        burn_data(&id, &[src.clone(), f.clone()], "Essai", Way::New, false, &|s, p| seen.lock().unwrap().push((s.to_string(), p))).unwrap();
        assert!(seen.lock().unwrap().iter().any(|(s, _)| s == "close"));
        let m = probe(&id).unwrap().unwrap();
        assert!(!m.blank);
        let err = burn_data(&id, &[f.clone()], "Deux", Way::New, true, &|_, _| {}).unwrap_err().to_string();
        assert!(err.starts_with("err.disc_appendable"), "{err}");
        // Disque resté ouvert : un fichier ajouté, les autres restent.
        let g = d.path().join("ajout.txt");
        std::fs::write(&g, b"ajout").unwrap();
        burn_data(&id, &[g.clone()], "Essai", Way::Append, true, &|_, _| {}).unwrap();
        let list = Command::new("xorriso").args(["-indev", &id, "-find", "/"]).output().unwrap();
        let text = String::from_utf8_lossy(&list.stdout).to_string();
        assert!(text.contains("'/ajout.txt'") && text.contains("'/Photos/a.txt'") && text.contains("'/note.txt'"), "{text}");
        burn_data(&id, &[f.clone()], "Deux", Way::Erase, true, &|_, _| {}).unwrap();
        let list = Command::new("xorriso").args(["-indev", &id, "-pvd_info", "-find", "/"]).output().unwrap();
        let text = String::from_utf8_lossy(&list.stdout).to_string() + &String::from_utf8_lossy(&list.stderr);
        assert!(text.contains("'/note.txt'") && !text.contains("/Photos"), "{text}");
        assert!(text.contains("DEUX"), "{text}");
        // Image ISO gravée telle quelle (disque non vide : accord d'effacement demandé).
        let iso = d.path().join("image.iso");
        make_iso(&src, &iso, "IMAGE", &|_| {}).unwrap();
        assert!(is_disc_image(&iso));
        assert!(!is_disc_image(&f));
        assert!(burn_iso(&id, &f, true, true, &|_, _| {}).unwrap_err().to_string().starts_with("err.disc_not_iso"));
        assert!(burn_iso(&id, &iso, false, true, &|_, _| {}).unwrap_err().to_string().starts_with("err.disc_not_blank"));
        let seen = std::sync::Mutex::new(Vec::new());
        burn_iso(&id, &iso, true, true, &|s, p| seen.lock().unwrap().push((s.to_string(), p))).unwrap();
        let written = std::fs::read(&img).unwrap();
        let wanted = std::fs::read(&iso).unwrap();
        assert_eq!(&written[..wanted.len()], &wanted[..], "l'image n'a pas été gravée telle quelle");
        assert!(seen.lock().unwrap().iter().any(|(s, _)| s == "close"));
        // Copier le disque dans une image ISO (lecteur d'essai : le fichier).
        let info = copy_info(&id).unwrap();
        assert_eq!(info.bytes, wanted.len() as u64, "{info:?}");
        assert_eq!(info.label, "IMAGE");
        let copy = d.path().join("copie.iso");
        let size = copy_to_iso(&id, &copy, &|_| {}).unwrap();
        assert_eq!(std::fs::read(&copy).unwrap(), wanted);
        assert_eq!(size, wanted.len() as u64);
        // Effacer : le disque redevient vierge ; un disque vide n'est pas effacé deux fois.
        erase(&id, false, &|_, _| {}).unwrap();
        assert!(probe(&id).unwrap().unwrap().blank);
        assert_eq!(erase(&id, false, &|_, _| {}).unwrap_err().to_string(), "err.disc_already_blank");
        assert_eq!(copy_info(&id).unwrap_err().to_string(), "err.disc_copy_blank");
        assert_eq!(copy_info("stdio:/nulle/part.img").unwrap_err().to_string(), "err.disc_no_reader");
    }

    #[test]
    fn burn_speeds_and_buffer() {
        let text = "Drive current: -outdev '/dev/sr0'\nMedia current: DVD+R\nWrite speed    :  22160k ,  16.0xD\nWrite speed    :  11080k ,   8.0xD\nWrite speed    :   5540k ,   4.0xD\nWrite speed L  :   5540k ,   4.0xD\nWrite speed H  :  22160k ,  16.0xD\nWrite speed 0  :  22160k ,  16.0xD\nWrite speed-1  :   5540k ,   4.0xD\n";
        let v = speeds_from_xorriso(text);
        assert_eq!(v.iter().map(|s| s.kbps).collect::<Vec<_>>(), vec![5540, 11080, 22160]);
        assert_eq!(v[2].x, 16.0);
        assert!(speeds_from_xorriso("xorriso : NOTE : Output device is not an MMC drive.\n").is_empty());
        assert_eq!(live_of("xorriso : UPDATE :   16 of   41 MB written (fifo 99%) [buf  50%]   9.1x."), Some((Some(99), Some(50), Some(9.1))));
        assert_eq!(live_of("Writing:  93648s 63.8% fifo 84% buf 50% 285.3xD"), Some((Some(84), Some(50), Some(285.3))));
        assert_eq!(live_of("Wrote 12 of 650 MB (Buffers 100%  98%)."), Some((Some(100), Some(98), None)));
        assert_eq!(live_of("xorriso : UPDATE : Thank you for being patient. Working since 3 seconds."), None);
        assert_eq!(live_stage(Some(99), None, Some(8.04)), "live 99 - 8.0");
        let dvdr = Media { kind: "DVD+R".into(), family: "dvd".into(), blank: true, erasable: false, writable: true, appendable: false, closed: false, free: None, capacity: None };
        let cdr = Media { kind: "CD-R".into(), family: "cd".into(), ..dvdr.clone() };
        let bd = Media { kind: "BD-R".into(), family: "bd".into(), ..dvdr.clone() };
        let dvdmr = Media { kind: "DVD-R".into(), ..dvdr.clone() };
        if cfg!(windows) {
            assert_eq!(simulate_problem(Some(&cdr)), Some("err.disc_sim_windows"));
        } else {
            assert_eq!(simulate_problem(Some(&dvdr)), Some("err.disc_sim_media"));
            assert_eq!(simulate_problem(Some(&bd)), Some("err.disc_sim_media"));
            assert_eq!(simulate_problem(Some(&cdr)), None);
            assert_eq!(simulate_problem(Some(&dvdmr)), None);
        }
        assert_eq!(one_x("dvd"), 1385.0);
        let items = [PathBuf::from("/a/photos")];
        let args = |o: BurnOptions| with_options(o, || xorriso_burn_args("/dev/sr0", &items, "A", Way::New, true, true)).iter().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
        let sim = args(BurnOptions { speed: Some(5540), simulate: true, verify: true });
        assert!(sim.contains("-speed 5540k") && sim.contains("-dummy on") && sim.ends_with("-close on -commit") && !sim.contains("-md5") && !sim.contains("-blank"), "{sim}");
        let ver = args(BurnOptions { verify: true, ..Default::default() });
        assert!(ver.starts_with("-abort_on FAILURE -md5 on -outdev") && ver.ends_with("-commit") && !ver.contains("-dummy"), "{ver}");
        assert_eq!(xorriso_error("libburn : SORRY : Simulation of write job not supported by drive and media").split(':').next(), Some("err.disc_sim_media"));
    }

    /// Avec xorriso (Linux) : simulation (rien n'est écrit), vitesse, vérification après la gravure
    /// (fichiers, image), et disque abîmé repéré.
    #[cfg(not(windows))]
    #[test]
    fn burn_options_on_test_file() {
        if crate::distro::which("xorriso").is_none() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let img = d.path().join("disque.img");
        std::fs::File::create(&img).unwrap().set_len(50 * 1024 * 1024).unwrap();
        let id = format!("stdio:{}", img.display());
        let src = d.path().join("Photos");
        std::fs::create_dir(&src).unwrap();
        std::fs::write(src.join("a.txt"), "bonjour TAMGA ".repeat(300)).unwrap();
        std::fs::write(src.join("b.bin"), (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect::<Vec<u8>>()).unwrap();
        let sim = BurnOptions { simulate: true, ..Default::default() };
        // Simulation : tout se passe comme une gravure, mais rien n'est écrit.
        with_options(sim.clone(), || burn_data(&id, &[src.clone()], "Essai", Way::New, true, &|_, _| {})).unwrap();
        assert!(probe(&id).unwrap().unwrap().blank, "la simulation a écrit sur le disque");
        assert!(std::fs::read(&img).unwrap().iter().all(|b| *b == 0));
        let iso = d.path().join("image.iso");
        make_iso(&src, &iso, "IMAGE", &|_| {}).unwrap();
        with_options(sim.clone(), || burn_iso(&id, &iso, false, true, &|_, _| {})).unwrap();
        assert!(probe(&id).unwrap().unwrap().blank);
        // Vitesse choisie et vérification : le disque est relu.
        let o = BurnOptions { speed: Some(1385), verify: true, simulate: false };
        let seen = std::sync::Mutex::new(Vec::new());
        with_options(o.clone(), || burn_data(&id, &[src.clone()], "Essai", Way::New, true, &|s, p| seen.lock().unwrap().push((s.to_string(), p)))).unwrap();
        assert!(seen.lock().unwrap().iter().any(|(s, p)| s == "verify" && *p == 100), "{:?}", seen.lock().unwrap());
        // Un essai n'efface rien : un disque déjà gravé est refusé.
        let err = with_options(sim.clone(), || burn_data(&id, &[src.clone()], "Essai", Way::Erase, true, &|_, _| {})).unwrap_err().to_string();
        assert_eq!(err, "err.disc_sim_blank");
        // Disque abîmé : un fichier changé est repéré.
        let mut bytes = std::fs::read(&img).unwrap();
        let at = bytes.windows(7).position(|w| w == b"bonjour").unwrap();
        bytes[at] = b'B';
        std::fs::write(&img, &bytes).unwrap();
        assert_eq!(verify_data_linux(&id, &|_, _| {}).unwrap_err().to_string(), "err.disc_verify");
        // Image gravée puis vérifiée ; un octet changé est repéré.
        let seen = std::sync::Mutex::new(Vec::new());
        with_options(o, || burn_iso(&id, &iso, true, true, &|s, p| seen.lock().unwrap().push((s.to_string(), p)))).unwrap();
        assert!(seen.lock().unwrap().iter().any(|(s, p)| s == "verify" && *p == 100));
        let mut bytes = std::fs::read(&img).unwrap();
        bytes[std::fs::metadata(&iso).unwrap().len() as usize - 5000] ^= 0xff;
        std::fs::write(&img, &bytes).unwrap();
        assert_eq!(verify_iso_linux(&id, &iso, &|_, _| {}).unwrap_err().to_string(), "err.disc_verify");
    }

    /// Vérification sous Windows : les fichiers gravés comparés à ceux de l'ordinateur.
    #[test]
    fn compare_burned_files() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("Photos");
        std::fs::create_dir_all(src.join("été")).unwrap();
        std::fs::write(src.join("a.txt"), "bonjour TAMGA ".repeat(300)).unwrap();
        std::fs::write(src.join("été").join("b.bin"), (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect::<Vec<u8>>()).unwrap();
        let copy = d.path().join("copie");
        std::fs::create_dir_all(copy.join("été")).unwrap();
        std::fs::write(copy.join("a.txt"), std::fs::read(src.join("a.txt")).unwrap()).unwrap();
        std::fs::write(copy.join("été").join("b.bin"), std::fs::read(src.join("été").join("b.bin")).unwrap()).unwrap();
        let mut done = 0;
        compare_tree(&src, &copy, &mut done, 1, &|_, _| {}).unwrap();
        assert_eq!(done, 4200 + 200_000);
        // Fichier changé, raccourci, ou absent : repéré.
        std::fs::write(copy.join("été").join("b.bin"), b"autre").unwrap();
        assert!(compare_tree(&src, &copy, &mut 0, 1, &|_, _| {}).is_err());
        std::fs::remove_file(copy.join("été").join("b.bin")).unwrap();
        assert!(compare_tree(&src, &copy, &mut 0, 1, &|_, _| {}).is_err());
        // Nom trop long pour le disque : retrouvé par son début.
        let long = "un nom de fichier vraiment très long pour un disque gravé avec Joliet qui coupe.txt";
        std::fs::write(src.join(long), b"x").unwrap();
        let src2 = src.join(long);
        std::fs::write(copy.join(long.chars().take(62).collect::<String>()), b"x").unwrap();
        compare_tree(&src2, &copy.join(long), &mut 0, 1, &|_, _| {}).unwrap();
    }

    /// Avec xorriso (Linux) : une vraie image, relue.
    #[test]
    fn real_iso() {
        if cfg!(windows) || crate::distro::which("xorriso").is_none() {
            eprintln!("xorriso absent : essai sauté");
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("Disque d'essai");
        std::fs::create_dir_all(src.join("sous-dossier")).unwrap();
        std::fs::write(src.join("lisez-moi.txt"), b"bonjour").unwrap();
        std::fs::write(src.join("sous-dossier/un nom de fichier assez long, avec des accents éàü.txt"), b"x").unwrap();
        let out = d.path().join("essai.iso");
        let seen = std::sync::Mutex::new(Vec::new());
        let size = make_iso(&src, &out, "Disque d'essai", &|p| seen.lock().unwrap().push(p)).unwrap();
        assert!(size >= 32 * 1024 && size % 2048 == 0, "taille {size}");
        assert_eq!(seen.lock().unwrap().last(), Some(&100));
        let list = Command::new("xorriso").args(["-indev"]).arg(&out).args(["-pvd_info", "-find", "/", "-type", "f"]).output().unwrap();
        let text = String::from_utf8_lossy(&list.stdout).to_string() + &String::from_utf8_lossy(&list.stderr);
        assert!(text.contains("/lisez-moi.txt"), "{text}");
        assert!(text.contains("un nom de fichier assez long, avec des accents éàü.txt"), "{text}");
        assert!(text.contains("DISQUE_D_ESSAI"), "{text}");
    }
}
