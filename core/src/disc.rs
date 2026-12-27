//! Graver et copier : images ISO (puis CD, DVD, Blu-ray et clés USB, version après version).
//! Burn and copy: ISO images (then CD, DVD, Blu-ray and USB drives, one release at a time).
//!
//! Linux : xorriso (projet libburnia), installé par TAMGA s'il manque.
//! Windows : IMAPI2, qui fait partie de Windows (rien à installer).

use anyhow::{anyhow, bail, Result};
use serde::Serialize;
use std::io::{BufRead, BufReader};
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
    if cfg!(windows) {
        return vec![];
    }
    ["xorriso"].into_iter().filter(|t| crate::distro::which(t).is_none()).collect()
}

/// Installe les outils qui manquent (Linux, mot de passe administrateur). Erreur s'il en manque encore.
pub fn install_tools(sys: &crate::distro::SystemInfo, elevation: crate::install::Elevation, on_line: impl FnMut(String) + Send + 'static) -> Result<()> {
    let missing = tools_missing();
    if missing.is_empty() {
        return Ok(());
    }
    let Some(m) = crate::sysrepo::Manager::detect(sys) else { bail!("err.disc_need_xorriso") };
    let needs: Vec<crate::builddeps::Need> = missing.iter().map(|t| crate::builddeps::Need::Tool(t.to_string())).collect();
    crate::builddeps::install(&needs, m, elevation, on_line)?;
    if !tools_missing().is_empty() {
        bail!("err.disc_need_xorriso");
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
fn run_lines(mut c: Command, on_line: &mut dyn FnMut(&str)) -> Result<(), String> {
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
        for l in BufReader::new(e).lines().map_while(|l| l.ok()) {
            crate::vlog!("graveur", "{l}");
            on_line(&l);
            last.push(l);
            if last.len() > 15 {
                last.remove(0);
            }
        }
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
