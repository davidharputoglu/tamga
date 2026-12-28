//! Mettre une image sur une clé USB, pour démarrer un ordinateur avec : l'image (.iso « hybride » des
//! distributions Linux, .img d'un disque) est copiée telle quelle au début de la clé, puis relue et
//! comparée. Tout ce qu'il y avait sur la clé est effacé.
//!
//! Sécurité : seules les clés et disques USB sont proposés, jamais le disque du système ; juste avant
//! d'écrire, l'étape administrateur vérifie que c'est toujours la même clé (taille, numéro de série) et
//! la démonte. Linux : un script `sh` lancé avec pkexec (sudo en mode texte), sans fichier. Windows : un
//! script PowerShell lancé en administrateur (fenêtre de Windows « Voulez-vous autoriser… »).
//!
//! Put an image on a USB stick to start a computer with it: the image (hybrid Linux .iso, disk .img) is
//! copied as is, then read back and compared. Only USB disks are offered, never the system disk.

use anyhow::{anyhow, bail, Result};
use serde::Serialize;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// Une clé (ou un disque) USB.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Stick {
    /// « /dev/sdb » (Linux), « disk:3 » (Windows), « file:/chemin » (essai).
    pub id: String,
    pub name: String,
    pub size: u64,
    pub serial: String,
    /// Ce qu'on y voit : noms des volumes (« MACLE (E:) »).
    pub volumes: Vec<String>,
    /// Plus de 256 Go : sans doute un disque dur (de sauvegarde ?), pas une clé.
    pub big: bool,
}

const BIG: u64 = 256_000_000_000;

/// Ce qu'est l'image choisie.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Image {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    /// « boot » : démarre depuis une clé (table de partitions) ; « windows » : installation de Windows ;
    /// « data » : image de disque qui ne démarre pas depuis une clé.
    pub kind: &'static str,
    pub label: String,
}

fn read_at(f: &mut std::fs::File, at: u64, buf: &mut [u8]) -> usize {
    if f.seek(SeekFrom::Start(at)).is_err() {
        return 0;
    }
    let mut got = 0;
    while got < buf.len() {
        match f.read(&mut buf[got..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => got += n,
        }
    }
    got
}

/// Une table de partitions au début (MBR avec au moins une partition, ou GPT) : l'image démarre telle quelle.
fn has_partitions(head: &[u8]) -> bool {
    if head.len() >= 520 && &head[512..520] == b"EFI PART" {
        return true;
    }
    head.len() >= 512 && head[510] == 0x55 && head[511] == 0xAA && (0..4).any(|i| head[446 + i * 16 + 4] != 0)
}

/// Les noms à la racine de la partie ISO 9660 (sans « ;1 »).
fn iso_root(f: &mut std::fs::File, pvd: &[u8]) -> Vec<String> {
    let rec = &pvd[156..190];
    let lba = u32::from_le_bytes(rec[2..6].try_into().unwrap()) as u64;
    let len = (u32::from_le_bytes(rec[10..14].try_into().unwrap()) as usize).min(64 * 2048);
    let mut dir = vec![0u8; len];
    let n = read_at(f, lba * 2048, &mut dir);
    dir.truncate(n);
    let mut names = Vec::new();
    let mut i = 0;
    while i < dir.len() {
        let l = dir[i] as usize;
        if l == 0 {
            // Fin du secteur : la suite commence au secteur suivant.
            i = (i / 2048 + 1) * 2048;
            continue;
        }
        if i + 33 > dir.len() || i + l > dir.len() {
            break;
        }
        let nl = dir[i + 32] as usize;
        let name = &dir[i + 33..(i + 33 + nl).min(i + l)];
        if !(nl == 1 && name[0] <= 1) {
            names.push(String::from_utf8_lossy(name).split(';').next().unwrap_or("").to_uppercase());
        }
        i += l;
    }
    names
}

/// Ce qu'est l'image : démarre-t-elle si on la copie sur une clé ?
pub fn image_info(path: &Path) -> Result<Image> {
    let mut f = std::fs::File::open(path).map_err(|_| anyhow!("err.discimg_missing: {}", path.display()))?;
    let bytes = f.metadata()?.len();
    let mut head = vec![0u8; 64 * 1024];
    let n = read_at(&mut f, 0, &mut head);
    head.truncate(n);
    let pvd = head.get(32768..32768 + 2048).filter(|p| p[0] == 1 && &p[1..6] == b"CD001");
    let label = pvd.map(|p| String::from_utf8_lossy(&p[40..72]).trim().to_string()).unwrap_or_default();
    // UDF (les ISO d'installation de Windows) : « NSR02 » ou « NSR03 » dans les secteurs 16 à 31.
    let udf = (16..32).any(|s| head.get(s * 2048 + 1..s * 2048 + 6).is_some_and(|m| m == b"NSR02" || m == b"NSR03"));
    let windows = {
        let up = label.to_uppercase();
        let named = ["CCCOMA", "CPBA", "CENA", "CCSA", "CPRA", "SSS_", "GRMC", "GSP1", "IR3_", "IR4_", "IR5_", "IR6_", "J_CCSA", "ESD-ISO"].iter().any(|p| up.starts_with(p))
            || ["X64FRE", "X86FRE", "A64FRE", "ARM64FRE", "X64CHK"].iter().any(|p| up.contains(p));
        let readme = udf && pvd.is_some_and(|p| iso_root(&mut f, p) == ["README.TXT"]);
        named || readme
    };
    let kind = if has_partitions(&head) {
        "boot"
    } else if windows && pvd.is_some() {
        "windows"
    } else if pvd.is_some() || udf {
        "data"
    } else {
        bail!("err.usb_not_image");
    };
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(Image { path: path.to_string_lossy().into_owned(), name, bytes, kind, label })
}

/// Pourquoi l'image ne peut pas aller sur cette clé (ou rien).
pub fn problem(stick: Option<&Stick>, img: &Image) -> Option<&'static str> {
    match img.kind {
        "windows" => return Some("err.usb_windows"),
        "data" => return Some("err.usb_not_boot"),
        _ => {}
    }
    let s = stick?;
    (img.bytes > s.size).then_some("err.usb_too_small")
}

/* ------------------------------------------------------------------ les clés */

/// Une clé d'essai (TAMGA_USB_TEST) : « file:/chemin » (un fichier), « dev:/dev/loop0 » (Linux, un
/// disque qui n'est pas USB), « disk:5 » (Windows, un disque virtuel).
fn test_target() -> Option<String> {
    std::env::var("TAMGA_USB_TEST").ok().filter(|v| !v.is_empty())
}

fn test_file_stick(path: &str) -> Option<Stick> {
    let size = std::fs::metadata(path).ok()?.len();
    Some(Stick { id: format!("file:{path}"), name: "Clé d'essai / test stick".into(), size, serial: String::new(), volumes: Vec::new(), big: false })
}

pub fn sticks() -> Vec<Stick> {
    let test = test_target();
    let mut v = Vec::new();
    if let Some(path) = test.as_deref().and_then(|t| t.strip_prefix("file:")) {
        v.extend(test_file_stick(path));
    }
    #[cfg(windows)]
    v.extend(windows_sticks());
    #[cfg(not(windows))]
    v.extend(linux_sticks(test.as_deref().and_then(|t| t.strip_prefix("dev:"))));
    v
}

fn find(id: &str) -> Result<Stick> {
    sticks().into_iter().find(|s| s.id == id).ok_or_else(|| anyhow!("err.usb_changed"))
}

fn json_u64(v: &serde_json::Value) -> u64 {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(0)
}

fn json_bool(v: &serde_json::Value) -> bool {
    v.as_bool().unwrap_or_else(|| matches!(v.as_str().map(str::trim), Some("1" | "true")) || v.as_u64() == Some(1))
}

fn json_str(v: &serde_json::Value) -> String {
    v.as_str().unwrap_or("").trim().to_string()
}

/// Les points de montage qui veulent dire « c'est le disque du système ».
const SYSTEM_MOUNTS: &[&str] = &["/", "/boot", "/boot/efi", "/efi", "/home", "/usr", "/var", "[SWAP]"];

/// Les clés USB d'après `lsblk -J` ; `test` : un disque à proposer même s'il n'est pas USB.
pub fn sticks_from_lsblk(text: &str, test: Option<&str>) -> Vec<Stick> {
    let Ok(j) = serde_json::from_str::<serde_json::Value>(text) else { return Vec::new() };
    let mut out = Vec::new();
    for d in j["blockdevices"].as_array().into_iter().flatten() {
        let path = match json_str(&d["path"]) {
            p if p.is_empty() => format!("/dev/{}", json_str(&d["name"])),
            p => p,
        };
        let is_test = test == Some(path.as_str());
        // Un disque d'essai peut être un « loop » (fichier vu comme un disque).
        if (json_str(&d["type"]) != "disk" && !is_test) || (json_str(&d["tran"]) != "usb" && !is_test) || json_bool(&d["ro"]) {
            continue;
        }
        let size = json_u64(&d["size"]);
        if size == 0 {
            continue;
        }
        let mut mounts = Vec::new();
        let mut volumes = Vec::new();
        let mut stack = vec![d];
        while let Some(n) = stack.pop() {
            let m = json_str(&n["mountpoint"]);
            if !m.is_empty() {
                mounts.push(m.clone());
            }
            // Le nom de chaque volume (aussi celui du disque entier, s'il n'a pas de partitions).
            let label = json_str(&n["label"]);
            let shown = if !label.is_empty() { label } else { m.rsplit('/').next().unwrap_or("").to_string() };
            if !shown.is_empty() && !volumes.contains(&shown) {
                volumes.push(shown);
            }
            stack.extend(n["children"].as_array().into_iter().flatten());
        }
        if mounts.iter().any(|m| SYSTEM_MOUNTS.contains(&m.as_str())) {
            continue;
        }
        volumes.reverse();
        let name = [json_str(&d["vendor"]), json_str(&d["model"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        out.push(Stick {
            id: path,
            name: if name.is_empty() { "USB".into() } else { name },
            size,
            serial: json_str(&d["serial"]),
            volumes,
            big: size > BIG,
        });
    }
    out
}

#[cfg(not(windows))]
fn linux_sticks(test: Option<&str>) -> Vec<Stick> {
    let out = std::process::Command::new("lsblk").args(["-J", "-b", "-o", "NAME,PATH,SIZE,TRAN,RO,TYPE,VENDOR,MODEL,SERIAL,LABEL,MOUNTPOINT"]).output();
    match out {
        Ok(o) if o.status.success() => sticks_from_lsblk(&String::from_utf8_lossy(&o.stdout), test),
        _ => Vec::new(),
    }
}

#[cfg(windows)]
const STICKS_PS1: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$test = $env:TAMGA_USB_TEST
$sys = $env:SystemDrive
$out = @()
foreach ($d in Get-CimInstance Win32_DiskDrive) {
  $isTest = $test -eq ('disk:' + $d.Index)
  if ($d.InterfaceType -ne 'USB' -and -not $isTest) { continue }
  $vols = @(); $system = $false
  foreach ($p in Get-CimAssociatedInstance -InputObject $d -ResultClassName Win32_DiskPartition) {
    foreach ($l in Get-CimAssociatedInstance -InputObject $p -ResultClassName Win32_LogicalDisk) {
      if ($l.DeviceID -eq $sys) { $system = $true }
      if ($l.VolumeName) { $vols += ($l.VolumeName + ' (' + $l.DeviceID + ')') } else { $vols += $l.DeviceID }
    }
  }
  if ($system -or -not $d.Size) { continue }
  $out += [pscustomobject]@{ id = 'disk:' + $d.Index; name = ([string]$d.Model -replace ' USB Device$', ''); size = [uint64]$d.Size; serial = ([string]$d.SerialNumber).Trim(); volumes = $vols }
}
ConvertTo-Json -InputObject @($out) -Compress -Depth 4
"#;

#[cfg(windows)]
fn windows_sticks() -> Vec<Stick> {
    let Ok(o) = crate::disc::powershell_cmd(STICKS_PS1).output() else { return Vec::new() };
    sticks_from_json(&String::from_utf8_lossy(&o.stdout))
}

/// Les clés d'après le JSON du script Windows (un tableau, ou un seul objet).
pub fn sticks_from_json(text: &str) -> Vec<Stick> {
    let Ok(j) = serde_json::from_str::<serde_json::Value>(text.trim()) else { return Vec::new() };
    let list = match j {
        serde_json::Value::Array(a) => a,
        o @ serde_json::Value::Object(_) => vec![o],
        _ => return Vec::new(),
    };
    list.iter()
        .filter_map(|d| {
            let size = json_u64(&d["size"]);
            let id = json_str(&d["id"]);
            (size > 0 && !id.is_empty()).then(|| Stick {
                id,
                name: match json_str(&d["name"]) {
                    n if n.is_empty() => "USB".into(),
                    n => n,
                },
                size,
                serial: json_str(&d["serial"]),
                volumes: match &d["volumes"] {
                    serde_json::Value::Array(a) => a.iter().map(json_str).filter(|s| !s.is_empty()).collect(),
                    serde_json::Value::String(s) if !s.is_empty() => vec![s.clone()],
                    _ => Vec::new(),
                },
                big: size > BIG,
            })
        })
        .collect()
}

/* ------------------------------------------------------------------ écrire */

/// Linux : le script qui écrit (en administrateur). Arguments : disque, image, taille de l'image,
/// taille et numéro de série attendus, « usb » / « test » (disque qui n'est pas USB) / « file ».
/// Lignes « TAMGA-USB step|write|verify … ».
#[cfg(not(windows))]
const LINUX_SH: &str = r#"dev=$1 img=$2 size=$3 want=$4 serial=$5 mode=$6
say() { printf 'TAMGA-USB %s\n' "$*"; }
if [ "$mode" != file ]; then
  [ -b "$dev" ] || { say changed; exit 3; }
  tran=$(lsblk -dn -o TRAN "$dev" 2>/dev/null | tr -d ' ')
  sz=$(lsblk -dn -b -o SIZE "$dev" 2>/dev/null | tr -d ' ')
  ro=$(lsblk -dn -o RO "$dev" 2>/dev/null | tr -d ' ')
  ser=$(lsblk -dn -o SERIAL "$dev" 2>/dev/null | sed 's/^ *//;s/ *$//')
  if [ "$mode" != test ] && [ "$tran" != usb ]; then say changed; exit 3; fi
  if [ "$sz" != "$want" ] || [ "$ser" != "$serial" ] || [ "$ro" != 0 ]; then say changed; exit 3; fi
  if lsblk -ln -o MOUNTPOINT "$dev" | grep -qxE '/|/boot|/boot/efi|/efi|/home|/usr|/var|\[SWAP\]'; then say system; exit 3; fi
  say step prepare
  for p in $(lsblk -ln -o PATH "$dev"); do
    if findmnt -rn -S "$p" >/dev/null 2>&1; then umount -A "$p" 2>/dev/null || umount "$p" || { say busy; exit 5; }; fi
  done
  for p in $(lsblk -ln -o PATH "$dev" | tail -n +2); do wipefs -a -q "$p" >/dev/null 2>&1; done
  wipefs -a -q "$dev" >/dev/null 2>&1 || dd if=/dev/zero of="$dev" bs=1M count=1 conv=fsync status=none
fi
say step write
mb=1048576 chunk=32
n=$(( (size + mb * chunk - 1) / (mb * chunk) ))
i=0
while [ "$i" -lt "$n" ]; do
  dd if="$img" of="$dev" bs=1M skip=$((i * chunk)) seek=$((i * chunk)) count=$chunk conv=notrunc,fsync status=none 2>&1 || { say write_error; exit 4; }
  i=$((i + 1))
  done_=$((i * chunk * mb)); [ "$done_" -gt "$size" ] && done_=$size
  say write "$done_"
done
sync
say step verify
direct=
if [ -b "$dev" ]; then blockdev --flushbufs "$dev" >/dev/null 2>&1; direct=iflag=direct; fi
i=0
while [ "$i" -lt "$n" ]; do
  off=$((i * chunk * mb)); len=$((size - off)); [ "$len" -gt $((chunk * mb)) ] && len=$((chunk * mb))
  a=$(dd if="$dev" bs=1M skip=$((i * chunk)) count=$chunk $direct status=none | head -c "$len" | sha256sum)
  b=$(dd if="$img" bs=1M skip=$((i * chunk)) count=$chunk status=none | head -c "$len" | sha256sum)
  [ "$a" = "$b" ] || { say verify_error; exit 6; }
  i=$((i + 1))
  say verify $((off + len))
done
say done
"#;

/// La ligne d'avancement du script : (étape, pour cent).
fn progress_line(line: &str, total: u64) -> Option<(&'static str, u32)> {
    let rest = line.trim().strip_prefix("TAMGA-USB ")?;
    let mut w = rest.split_whitespace();
    let pct = |v: Option<&str>| v.and_then(|v| v.parse::<u64>().ok()).map(|b| (b.min(total) * 100 / total.max(1)) as u32);
    match w.next()? {
        "step" => match w.next()? {
            "prepare" => Some(("prepare", 0)),
            "write" => Some(("write", 0)),
            "verify" => Some(("verify", 0)),
            _ => None,
        },
        "write" => Some(("write", pct(w.next())?)),
        "verify" => Some(("verify", pct(w.next())?)),
        "pct-write" => Some(("write", w.next()?.parse().ok()?)),
        "pct-verify" => Some(("verify", w.next()?.parse().ok()?)),
        _ => None,
    }
}

/// Le message d'erreur d'après le code de sortie du script.
fn exit_error(code: i32, log: &[String]) -> anyhow::Error {
    let tail = log.iter().filter(|l| !l.starts_with("TAMGA-USB")).rev().take(6).cloned().collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    let key = match code {
        // pkexec : fenêtre fermée (126) ou mauvais mot de passe (127) ; Windows : « Non » (1223).
        126 | 127 | 1223 => "err.usb_refused",
        3 if log.iter().any(|l| l.trim() == "TAMGA-USB system") => "err.usb_system",
        3 => "err.usb_changed",
        5 => "err.usb_busy",
        6 => "err.usb_verify",
        _ => "err.usb_write",
    };
    if tail.is_empty() || key != "err.usb_write" {
        anyhow!("{key}")
    } else {
        anyhow!("{key}: {tail}")
    }
}

/// Met l'image sur la clé, puis la relit pour comparer. `progress(étape, %)` : « prepare », « write »,
/// « verify ». `elevation` : comment demander les droits d'administrateur sous Linux.
pub fn write(id: &str, image: &Path, elevation: crate::install::Elevation, progress: &dyn Fn(&str, u32)) -> Result<()> {
    let img = image_info(image)?;
    let stick = find(id)?;
    if let Some(p) = problem(Some(&stick), &img) {
        bail!("{p}");
    }
    let image = std::path::absolute(image)?;
    #[cfg(windows)]
    {
        let _ = elevation;
        write_windows(&stick, &image, img.bytes, progress)
    }
    #[cfg(not(windows))]
    {
        write_linux(&stick, &image, img.bytes, elevation, progress)
    }
}

#[cfg(not(windows))]
fn write_linux(stick: &Stick, image: &Path, bytes: u64, elevation: crate::install::Elevation, progress: &dyn Fn(&str, u32)) -> Result<()> {
    let (dev, mode) = match stick.id.strip_prefix("file:") {
        Some(f) => (f.to_string(), "file"),
        None if test_target().as_deref() == Some(&format!("dev:{}", stick.id)) => (stick.id.clone(), "test"),
        None => (stick.id.clone(), "usb"),
    };
    let mut argv: Vec<String> = vec!["sh".into(), "-c".into(), LINUX_SH.into(), "tamga-usb".into(), dev, image.to_string_lossy().into_owned(), bytes.to_string(), stick.size.to_string(), stick.serial.clone(), mode.into()];
    if mode != "file" && !crate::install::is_root() {
        match elevation {
            crate::install::Elevation::Pkexec => {
                if crate::distro::which("pkexec").is_none() {
                    bail!("err.no_pkexec");
                }
                argv.insert(0, "pkexec".into());
            }
            crate::install::Elevation::Sudo => argv.insert(0, "sudo".into()),
        }
    }
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let worker = std::thread::spawn(move || {
        let mut c = std::process::Command::new(&argv[0]);
        c.args(&argv[1..]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        let mut child = c.spawn()?;
        let mut threads = Vec::new();
        for r in [child.stdout.take().map(|o| Box::new(o) as Box<dyn Read + Send>), child.stderr.take().map(|e| Box::new(e) as Box<dyn Read + Send>)].into_iter().flatten() {
            let tx = tx.clone();
            threads.push(std::thread::spawn(move || {
                use std::io::BufRead;
                for l in std::io::BufReader::new(r).lines().map_while(Result::ok) {
                    let _ = tx.send(l);
                }
            }));
        }
        drop(tx);
        for t in threads {
            let _ = t.join();
        }
        anyhow::Ok(child.wait()?.code().unwrap_or(-1))
    });
    let mut log = Vec::new();
    for l in rx {
        crate::vlog!("usb", "{l}");
        if let Some((stage, pct)) = progress_line(&l, bytes) {
            progress(stage, pct);
        }
        log.push(l);
    }
    let code = worker.join().map_err(|_| anyhow!("err.usb_write"))??;
    if code != 0 || !log.iter().any(|l| l.trim() == "TAMGA-USB done") {
        return Err(exit_error(if code == 0 { 4 } else { code }, &log));
    }
    Ok(())
}

/// Windows : le script qui écrit (en administrateur), avec ses réglages dans un fichier JSON.
#[cfg(windows)]
const USB_PS1: &str = r#"
param([string]$ParamsFile)
$ErrorActionPreference = 'Stop'
$P = Get-Content -Raw -Encoding UTF8 $ParamsFile | ConvertFrom-Json
$log = $P.log
function Say([string]$t) { Add-Content -Path $log -Value ('TAMGA-USB ' + $t) -Encoding UTF8 }
try {
  $target = $P.target
  if ($P.disk -ge 0) {
    $d = Get-CimInstance Win32_DiskDrive | Where-Object { $_.Index -eq $P.disk }
    $sys = $env:SystemDrive
    $system = $false
    if ($d) {
      foreach ($p in Get-CimAssociatedInstance -InputObject $d -ResultClassName Win32_DiskPartition) {
        foreach ($l in Get-CimAssociatedInstance -InputObject $p -ResultClassName Win32_LogicalDisk) { if ($l.DeviceID -eq $sys) { $system = $true } }
      }
    }
    if (-not $d -or ($d.InterfaceType -ne 'USB' -and -not $P.test) -or [uint64]$d.Size -ne [uint64]$P.want -or ([string]$d.SerialNumber).Trim() -ne $P.serial) { Say 'changed'; exit 3 }
    if ($system) { Say 'system'; exit 3 }
    Say 'step prepare'
    try { Get-Disk -Number $P.disk | Clear-Disk -RemoveData -RemoveOEM -Confirm:$false } catch { }
    $target = '\\.\PhysicalDrive' + $P.disk
  }
  Add-Type -TypeDefinition @'
using System;
using System.IO;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
public static class TamgaUsb {
  [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
  static extern SafeFileHandle CreateFile(string name, uint access, uint share, IntPtr sa, uint disp, uint flags, IntPtr tpl);
  [DllImport("kernel32.dll", SetLastError = true)]
  static extern bool WriteFile(SafeFileHandle h, IntPtr buf, uint n, out uint done, IntPtr ov);
  [DllImport("kernel32.dll", SetLastError = true)]
  static extern bool ReadFile(SafeFileHandle h, IntPtr buf, uint n, out uint done, IntPtr ov);
  [DllImport("kernel32.dll", SetLastError = true)]
  static extern bool SetFilePointerEx(SafeFileHandle h, long dist, out long pos, uint method);
  [DllImport("kernel32.dll", SetLastError = true)]
  static extern bool FlushFileBuffers(SafeFileHandle h);
  [DllImport("kernel32.dll", SetLastError = true)]
  static extern bool DeviceIoControl(SafeFileHandle h, uint code, IntPtr inb, uint insz, IntPtr outb, uint outsz, out uint ret, IntPtr ov);
  [DllImport("kernel32.dll")]
  static extern IntPtr VirtualAlloc(IntPtr a, UIntPtr size, uint type, uint protect);
  [DllImport("kernel32.dll")]
  static extern bool VirtualFree(IntPtr a, UIntPtr size, uint type);
  const uint READ = 0x80000000, WRITE = 0x40000000, SHARE = 3, OPEN = 3, NOBUF = 0x20000000, THROUGH = 0x80000000;
  const int CHUNK = 1 << 20;

  static SafeFileHandle Open(string target, bool write) {
    var h = CreateFile(target, READ | (write ? WRITE : 0), SHARE, IntPtr.Zero, OPEN, NOBUF | THROUGH, IntPtr.Zero);
    if (h.IsInvalid) throw new IOException("CreateFile " + target + " : " + Marshal.GetLastWin32Error());
    return h;
  }

  static void Seek(SafeFileHandle h, long at) {
    long pos;
    if (!SetFilePointerEx(h, at, out pos, 0)) throw new IOException("SetFilePointerEx : " + Marshal.GetLastWin32Error());
  }

  // Lit un morceau de l'image (complété de zéros jusqu'à une taille multiple de 4096).
  static int Piece(FileStream img, long at, byte[] tmp, IntPtr buf, long size) {
    int want = (int)Math.Min(CHUNK, size - at);
    img.Position = at;
    int got = 0;
    while (got < want) { int n = img.Read(tmp, got, want - got); if (n <= 0) break; got += n; }
    if (got != want) throw new IOException("image");
    int padded = (want + 4095) & ~4095;
    Array.Clear(tmp, want, padded - want);
    Marshal.Copy(tmp, 0, buf, padded);
    return padded;
  }

  public static void Write(string target, string image, long size, Action<string> say) {
    IntPtr buf = VirtualAlloc(IntPtr.Zero, (UIntPtr)CHUNK, 0x3000, 4);
    byte[] tmp = new byte[CHUNK];
    try {
      using (var img = new FileStream(image, FileMode.Open, FileAccess.Read, FileShare.Read))
      using (var h = Open(target, true)) {
        long chunks = (size + CHUNK - 1) / CHUNK;
        int last = -1;
        // Le premier morceau (la table des partitions) en dernier : Windows ne voit rien avant la fin.
        for (long k = 1; k <= chunks; k++) {
          long c = k == chunks ? 0 : k;
          long at = c * CHUNK;
          int n = Piece(img, at, tmp, buf, size);
          Seek(h, at);
          uint done;
          if (!WriteFile(h, buf, (uint)n, out done, IntPtr.Zero) || done != n) throw new IOException("WriteFile : " + Marshal.GetLastWin32Error());
          int pct = (int)(k * 100 / chunks);
          if (pct != last) { say("pct-write " + pct); last = pct; }
        }
        FlushFileBuffers(h);
        uint r;
        DeviceIoControl(h, 0x70140, IntPtr.Zero, 0, IntPtr.Zero, 0, out r, IntPtr.Zero);
      }
    } finally { VirtualFree(buf, UIntPtr.Zero, 0x8000); }
  }

  public static bool Verify(string target, string image, long size, Action<string> say) {
    IntPtr buf = VirtualAlloc(IntPtr.Zero, (UIntPtr)CHUNK, 0x3000, 4);
    byte[] tmp = new byte[CHUNK];
    byte[] got = new byte[CHUNK];
    try {
      using (var img = new FileStream(image, FileMode.Open, FileAccess.Read, FileShare.Read))
      using (var h = Open(target, false)) {
        long chunks = (size + CHUNK - 1) / CHUNK;
        int last = -1;
        for (long c = 0; c < chunks; c++) {
          long at = c * CHUNK;
          int n = Piece(img, at, tmp, buf, size);
          Seek(h, at);
          uint done;
          if (!ReadFile(h, buf, (uint)n, out done, IntPtr.Zero) || done != n) throw new IOException("ReadFile : " + Marshal.GetLastWin32Error());
          Marshal.Copy(buf, got, 0, n);
          int want = (int)Math.Min(CHUNK, size - at);
          for (int i = 0; i < want; i++) if (got[i] != tmp[i]) return false;
          int pct = (int)((c + 1) * 100 / chunks);
          if (pct != last) { say("pct-verify " + pct); last = pct; }
        }
      }
    } finally { VirtualFree(buf, UIntPtr.Zero, 0x8000); }
    return true;
  }
}
'@
  $say = [Action[string]]{ param($t) Say $t }
  Say 'step write'
  [TamgaUsb]::Write($target, $P.image, [int64]$P.size, $say)
  Say 'step verify'
  if (-not [TamgaUsb]::Verify($target, $P.image, [int64]$P.size, $say)) { Say 'verify_error'; exit 6 }
  Say 'done'
  exit 0
} catch {
  Add-Content -Path $log -Value ($_.Exception.Message) -Encoding UTF8
  exit 4
}
"#;

#[cfg(windows)]
fn write_windows(stick: &Stick, image: &Path, bytes: u64, progress: &dyn Fn(&str, u32)) -> Result<()> {
    let dir = tempfile::Builder::new().prefix("tamga-usb-").tempdir()?;
    let script = dir.path().join("usb.ps1");
    let params = dir.path().join("usb.json");
    let log = dir.path().join("usb.log");
    // Le script en UTF-8 avec BOM (Windows PowerShell 5.1 lit sinon en ANSI).
    let mut s = vec![0xEF, 0xBB, 0xBF];
    s.extend(USB_PS1.as_bytes());
    std::fs::write(&script, s)?;
    std::fs::write(&log, b"")?;
    let (disk, target) = match stick.id.strip_prefix("disk:") {
        Some(n) => (n.parse::<i64>().map_err(|_| anyhow!("err.usb_changed"))?, String::new()),
        None => (-1, stick.id.strip_prefix("file:").unwrap_or(&stick.id).to_string()),
    };
    let test = test_target().as_deref() == Some(stick.id.as_str());
    let p = serde_json::json!({
        "disk": disk, "target": target, "image": image.to_string_lossy(), "size": bytes,
        "want": stick.size, "serial": stick.serial, "test": test, "log": log.to_string_lossy(),
    });
    std::fs::write(&params, serde_json::to_vec(&p)?)?;
    let q = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let inner = format!("-NoProfile -ExecutionPolicy Bypass -File \"{}\" \"{}\"", q(&script), q(&params));
    // Un disque : la fenêtre de Windows demande l'autorisation (administrateur) ; un fichier d'essai : non.
    let outer = if disk >= 0 {
        format!(
            "try {{ $p = Start-Process -FilePath powershell.exe -Verb RunAs -WindowStyle Hidden -PassThru -Wait -ArgumentList '{inner}'; exit $p.ExitCode }} catch {{ $e = $_.Exception; while ($e) {{ if ($e.NativeErrorCode -eq 1223) {{ exit 1223 }}; $e = $e.InnerException }}; exit 2 }}"
        )
    } else {
        format!("& powershell.exe {inner}; exit $LASTEXITCODE")
    };
    let mut child = crate::disc::powershell_cmd(&outer).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn()?;
    let mut seen = 0usize;
    let mut lines: Vec<String> = Vec::new();
    let mut read_log = |lines: &mut Vec<String>| {
        if let Ok(t) = std::fs::read(&log) {
            let t = String::from_utf8_lossy(&t).trim_start_matches('\u{feff}').to_string();
            let all: Vec<&str> = t.lines().collect();
            // La dernière ligne peut être en cours d'écriture : elle attend le tour suivant.
            let complete = if t.ends_with('\n') { all.len() } else { all.len().saturating_sub(1) };
            for l in &all[seen.min(complete)..complete] {
                if let Some((stage, pct)) = progress_line(l, bytes) {
                    progress(stage, pct);
                }
                lines.push(l.to_string());
            }
            seen = seen.max(complete);
        }
    };
    let code = loop {
        read_log(&mut lines);
        if let Some(st) = child.try_wait()? {
            break st.code().unwrap_or(-1);
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    };
    std::thread::sleep(std::time::Duration::from_millis(100));
    read_log(&mut lines);
    if let Ok(t) = std::fs::read_to_string(&log) {
        let last = t.lines().last().unwrap_or("").trim().to_string();
        if !last.is_empty() && !lines.contains(&last) {
            lines.push(last);
        }
    }
    if code != 0 || !lines.iter().any(|l| l.trim() == "TAMGA-USB done") {
        return Err(exit_error(if code == 0 { 4 } else { code }, &lines));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lsblk_usb_only_never_system() {
        let j = r#"{"blockdevices":[
          {"name":"nvme0n1","path":"/dev/nvme0n1","size":512110190592,"tran":"nvme","ro":false,"type":"disk","vendor":null,"model":"Samsung SSD","serial":"S1","label":null,"mountpoint":null,
            "children":[{"name":"nvme0n1p2","path":"/dev/nvme0n1p2","size":500000000000,"tran":null,"ro":false,"type":"part","label":null,"mountpoint":"/"}]},
          {"name":"sdb","path":"/dev/sdb","size":"16008609792","tran":"usb","ro":"0","type":"disk","vendor":"SanDisk ","model":"Cruzer Blade","serial":"4C53","label":null,"mountpoint":null,
            "children":[{"name":"sdb1","path":"/dev/sdb1","size":"16007561216","tran":null,"ro":"0","type":"part","label":"MACLE","mountpoint":"/media/david/MACLE"}]},
          {"name":"sdc","path":"/dev/sdc","size":2000398934016,"tran":"usb","ro":false,"type":"disk","vendor":"WD","model":"Elements","serial":"W1","label":null,"mountpoint":null,
            "children":[{"name":"sdc1","path":"/dev/sdc1","size":2000397885440,"type":"part","label":null,"mountpoint":"/media/david/Sauvegarde 2024"}]},
          {"name":"sdd","path":"/dev/sdd","size":64000000000,"tran":"usb","ro":false,"type":"disk","vendor":"Kingston","model":"DataTraveler","serial":"K9","label":null,"mountpoint":null,
            "children":[{"name":"sdd1","path":"/dev/sdd1","size":64000000000,"type":"part","label":null,"mountpoint":"/"}]},
          {"name":"sr0","path":"/dev/sr0","size":1073741312,"tran":"usb","ro":false,"type":"rom","model":"DVD"},
          {"name":"loop0","path":"/dev/loop0","size":104857600,"tran":null,"ro":false,"type":"loop"}
        ]}"#;
        let s = sticks_from_lsblk(j, None);
        assert_eq!(s.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["/dev/sdb", "/dev/sdc"]);
        assert_eq!((s[0].name.as_str(), s[0].size, s[0].serial.as_str(), s[0].big), ("SanDisk Cruzer Blade", 16008609792, "4C53", false));
        assert_eq!(s[0].volumes, ["MACLE"]);
        assert_eq!((s[1].big, s[1].volumes.clone()), (true, vec!["Sauvegarde 2024".to_string()]));
        // Un disque d'essai qui n'est pas USB : seulement s'il est demandé (et un « loop » n'est pas un « disk »).
        let j2 = r#"{"blockdevices":[{"name":"sde","path":"/dev/sde","size":104857600,"tran":"sata","ro":false,"type":"disk","model":"Essai","serial":"","label":"ENTIER","mountpoint":"/media/x/ENTIER"}]}"#;
        assert!(sticks_from_lsblk(j2, None).is_empty());
        // Système de fichiers sur le disque entier (sans partitions) : son nom est montré.
        assert_eq!(sticks_from_lsblk(j2, Some("/dev/sde"))[0].volumes, ["ENTIER"]);
    }

    #[test]
    fn windows_json() {
        let one = r#"{"id":"disk:2","name":"SanDisk Ultra","size":15999999999,"serial":"AA ","volumes":"CLE (E:)"}"#;
        let s = sticks_from_json(one);
        assert_eq!((s[0].id.as_str(), s[0].serial.as_str(), s[0].volumes.clone()), ("disk:2", "AA", vec!["CLE (E:)".to_string()]));
        let many = r#"[{"id":"disk:2","name":"","size":8000000000,"serial":"","volumes":[]},{"id":"disk:3","name":"WD","size":3000000000000,"serial":"X","volumes":["A (F:)","G:"]}]"#;
        let s = sticks_from_json(many);
        assert_eq!((s[0].name.as_str(), s[1].big, s[1].volumes.len()), ("USB", true, 2));
        assert!(sticks_from_json("").is_empty());
    }

    #[test]
    fn progress_lines() {
        assert_eq!(progress_line("TAMGA-USB step prepare", 100), Some(("prepare", 0)));
        assert_eq!(progress_line("TAMGA-USB write 50", 200), Some(("write", 25)));
        assert_eq!(progress_line("TAMGA-USB verify 200", 200), Some(("verify", 100)));
        assert_eq!(progress_line("TAMGA-USB pct-write 42", 0), Some(("write", 42)));
        assert_eq!(progress_line("dd: erreur", 100), None);
        assert_eq!(exit_error(127, &[]).to_string(), "err.usb_refused");
        assert_eq!(exit_error(1223, &[]).to_string(), "err.usb_refused");
        assert_eq!(exit_error(3, &["TAMGA-USB system".into()]).to_string(), "err.usb_system");
        assert_eq!(exit_error(3, &["TAMGA-USB changed".into()]).to_string(), "err.usb_changed");
        assert_eq!(exit_error(4, &["dd: No space left on device".into()]).to_string(), "err.usb_write: dd: No space left on device");
    }

    fn iso(label: &str, root: &[&str], udf: bool, mbr: bool) -> Vec<u8> {
        let mut b = vec![0u8; 40 * 2048];
        if mbr {
            b[510] = 0x55;
            b[511] = 0xAA;
            b[446 + 4] = 0x17;
        }
        let p = &mut b[16 * 2048..17 * 2048];
        p[0] = 1;
        p[1..6].copy_from_slice(b"CD001");
        let mut l = label.as_bytes().to_vec();
        l.resize(32, b' ');
        p[40..72].copy_from_slice(&l);
        // Racine au secteur 20.
        p[156] = 34;
        p[158..162].copy_from_slice(&20u32.to_le_bytes());
        p[166..170].copy_from_slice(&2048u32.to_le_bytes());
        if udf {
            b[18 * 2048 + 1..18 * 2048 + 6].copy_from_slice(b"NSR02");
        }
        let mut at = 20 * 2048;
        for name in [&"\0"[..], "\u{1}"].iter().chain(root.iter()) {
            let n = name.as_bytes();
            let len = 33 + n.len() + (n.len() + 1) % 2;
            b[at] = len as u8;
            b[at + 32] = n.len() as u8;
            b[at + 33..at + 33 + n.len()].copy_from_slice(n);
            at += len;
        }
        b
    }

    #[test]
    fn image_kinds() {
        let d = tempfile::tempdir().unwrap();
        let w = |n: &str, b: Vec<u8>| {
            let p = d.path().join(n);
            std::fs::write(&p, b).unwrap();
            image_info(&p).unwrap()
        };
        // Ubuntu, Fedora… : hybride (table de partitions) → démarre.
        let u = w("ubuntu.iso", iso("Ubuntu 24.04 LTS amd64", &["BOOT", "CASPER", "EFI"], false, true));
        assert_eq!((u.kind, u.label.as_str()), ("boot", "Ubuntu 24.04 LTS amd64"));
        // Windows : par son nom, ou par sa racine ISO 9660 qui ne contient que README.TXT (avec UDF).
        assert_eq!(w("win.iso", iso("CCCOMA_X64FRE_FR-FR_DV9", &["README.TXT;1"], true, false)).kind, "windows");
        assert_eq!(w("win2.iso", iso("MON_WINDOWS", &["README.TXT;1"], true, false)).kind, "windows");
        // Un simple disque de données.
        let v = w("vacances.iso", iso("VACANCES", &["PHOTOS"], false, false));
        assert_eq!(v.kind, "data");
        assert_eq!(problem(None, &v), Some("err.usb_not_boot"));
        // Une image de disque (.img, Raspberry Pi…) : table GPT.
        let mut gpt = vec![0u8; 4096];
        gpt[512..520].copy_from_slice(b"EFI PART");
        assert_eq!(w("pi.img", gpt).kind, "boot");
        // Pas une image.
        std::fs::write(d.path().join("texte.img"), b"bonjour").unwrap();
        assert_eq!(image_info(&d.path().join("texte.img")).unwrap_err().to_string(), "err.usb_not_image");
        // Trop grande pour la clé.
        let s = Stick { id: "file:x".into(), name: "x".into(), size: 1000, serial: String::new(), volumes: vec![], big: false };
        assert_eq!(problem(Some(&s), &u), Some("err.usb_too_small"));
    }

    /// L'écriture et la relecture, avec le vrai script, sur une clé d'essai (un fichier).
    #[test]
    #[cfg(not(windows))]
    fn write_to_test_file() {
        let d = tempfile::tempdir().unwrap();
        let mut image = iso("ESSAI", &["BOOT"], false, true);
        image.extend((0..(70 * 1024 * 1024)).map(|i| (i * 7 + i / 4096) as u8));
        let img = d.path().join("essai.iso");
        std::fs::write(&img, &image).unwrap();
        let cle = d.path().join("cle.img");
        std::fs::write(&cle, vec![0xEEu8; 100 * 1024 * 1024]).unwrap();
        let st = test_file_stick(&cle.to_string_lossy()).unwrap();
        let steps = std::sync::Mutex::new(Vec::new());
        write_linux(&st, &img, image.len() as u64, crate::install::Elevation::Sudo, &|s, p| steps.lock().unwrap().push((s.to_string(), p))).unwrap();
        let got = std::fs::read(&cle).unwrap();
        assert!(got[..image.len()] == image[..]);
        assert!(got[image.len()..].iter().all(|&b| b == 0xEE));
        let steps = steps.into_inner().unwrap();
        assert!(steps.contains(&("write".into(), 100)) && steps.contains(&("verify".into(), 100)), "{steps:?}");
        assert!(!steps.iter().any(|(s, _)| s == "prepare"));
        // Clé trop petite : refusé avant d'écrire.
        let petite = d.path().join("petite.img");
        std::fs::write(&petite, vec![0u8; 1024 * 1024]).unwrap();
        std::env::set_var("TAMGA_USB_TEST", format!("file:{}", petite.display()));
        let e = write(&format!("file:{}", petite.display()), &img, crate::install::Elevation::Sudo, &|_, _| {}).unwrap_err();
        std::env::remove_var("TAMGA_USB_TEST");
        assert_eq!(e.to_string(), "err.usb_too_small");
    }
}
