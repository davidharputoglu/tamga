//! Format des installateurs (setup.exe) et programmes portables Windows créés par TAMGA.
//! Format of the Windows installers and portable programs made by TAMGA.
//!
//! Un tel fichier est le petit programme d'installation de TAMGA (le « lanceur »), suivi de :
//!   1. les fichiers du programme, dans une archive .zip ;
//!   2. la description de l'installation (JSON, [`Manifest`]) ;
//!   3. un pied de 44 octets ([`Footer`]) qui dit où trouver les deux.
//! Windows ignore ce qui suit la fin du programme : le fichier reste un .exe normal.

pub mod port;

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};

/// Signature à la toute fin du fichier.
pub const MAGIC: &[u8; 8] = b"TAMGASFX";
/// Version du format.
pub const FORMAT: u32 = 1;
/// Taille du pied.
pub const FOOTER_LEN: u64 = 44;

/// Langues connues du lanceur (celles de TAMGA).
pub const LANGUAGES: &[&str] = &["fr", "en", "tr", "es", "it", "pt", "ar"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Installateur (setup.exe) : assistant, raccourcis, désinstallation.
    Setup,
    /// Programme portable : se lance sans installation.
    Portable,
    /// Désinstallateur (copié dans le dossier du programme installé).
    Uninstall,
    /// Menu et lanceur de TamgaPort, à la racine d'une clé USB (voir [`port`]).
    Port,
}

/// Comment lancer le programme une fois installé (chemins relatifs au dossier d'installation).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Launch {
    /// Programme à lancer : « MonProgramme.exe » ou « jre\bin\javaw.exe ».
    pub exe: String,
    /// Arguments ; « {app} » est remplacé par le dossier d'installation.
    #[serde(default)]
    pub args: Vec<String>,
    /// Programme en mode console (ligne de commande) : version console du programme
    /// (« jre\bin\java.exe »), utilisée par la version portable lancée depuis un terminal.
    #[serde(default)]
    pub console_exe: Option<String>,
    /// Programme en ligne de commande (pas de fenêtre).
    #[serde(default)]
    pub console: bool,
}

/// Élément à installer (au choix dans l'installation personnalisée).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Component {
    pub id: String,
    /// Nom affiché, par langue (« fr » → « Documentation »). La clé "" sert par défaut.
    pub names: BTreeMap<String, String>,
    /// Toujours installé.
    #[serde(default)]
    pub required: bool,
    /// Coché au départ.
    #[serde(default = "yes")]
    pub default: bool,
    /// Fichiers de l'élément : chemins (dans l'archive) qui commencent ainsi.
    pub prefixes: Vec<String>,
}

/// Type de fichier ouvert par le programme (« .monformat »).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Association {
    /// Extension, avec le point : « .bjt ».
    pub ext: String,
    /// Description, par langue.
    #[serde(default)]
    pub descriptions: BTreeMap<String, String>,
}

/// Description complète d'un installateur ou d'un programme portable.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub kind: Option<Kind>,
    /// Nom technique (dossier, clé de registre) : « bonjour-tamga ».
    pub id: String,
    /// Nom affiché : « Bonjour TAMGA ».
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub url: String,
    /// Langues proposées (vide = toutes celles du lanceur). La première sert par défaut.
    #[serde(default)]
    pub languages: Vec<String>,
    /// Licence à accepter, par langue (la clé "" sert par défaut). Vide = pas de page.
    #[serde(default)]
    pub license: BTreeMap<String, String>,
    pub launch: Launch,
    /// Icône du programme (fichier .ico dans l'archive).
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub components: Vec<Component>,
    #[serde(default)]
    pub associations: Vec<Association>,
    /// Raccourci sur le Bureau coché au départ.
    #[serde(default = "yes")]
    pub desktop_shortcut: bool,
    /// Entrée dans le menu Démarrer cochée au départ.
    #[serde(default = "yes")]
    pub start_menu: bool,
    /// Taille une fois installé (octets).
    #[serde(default)]
    pub installed_size: u64,
    /// Empreinte du contenu (dossier des programmes portables).
    #[serde(default)]
    pub content_hash: String,
}

fn yes() -> bool {
    true
}

impl Manifest {
    /// Texte dans la langue voulue, sinon la valeur par défaut, sinon la première.
    pub fn pick<'a>(map: &'a BTreeMap<String, String>, lang: &str) -> Option<&'a str> {
        map.get(lang).or_else(|| map.get("")).or_else(|| map.get("en")).or_else(|| map.values().next()).map(String::as_str)
    }

    /// Langues proposées, dans l'ordre (celles du lanceur si la liste est vide).
    pub fn offered_languages(&self) -> Vec<String> {
        let v: Vec<String> = self.languages.iter().filter(|l| LANGUAGES.contains(&l.as_str())).cloned().collect();
        if v.is_empty() {
            LANGUAGES.iter().map(|s| s.to_string()).collect()
        } else {
            v
        }
    }
}

/// Pied du fichier : où sont l'archive et la description.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Footer {
    pub payload_offset: u64,
    pub payload_len: u64,
    pub manifest_offset: u64,
    pub manifest_len: u64,
    pub format: u32,
}

impl Footer {
    pub fn to_bytes(&self) -> [u8; FOOTER_LEN as usize] {
        let mut b = [0u8; FOOTER_LEN as usize];
        b[0..8].copy_from_slice(&self.payload_offset.to_le_bytes());
        b[8..16].copy_from_slice(&self.payload_len.to_le_bytes());
        b[16..24].copy_from_slice(&self.manifest_offset.to_le_bytes());
        b[24..32].copy_from_slice(&self.manifest_len.to_le_bytes());
        b[32..36].copy_from_slice(&self.format.to_le_bytes());
        b[36..44].copy_from_slice(MAGIC);
        b
    }

    pub fn from_bytes(b: &[u8]) -> Option<Footer> {
        if b.len() != FOOTER_LEN as usize || &b[36..44] != MAGIC {
            return None;
        }
        let u = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
        Some(Footer { payload_offset: u(0), payload_len: u(8), manifest_offset: u(16), manifest_len: u(24), format: u32::from_le_bytes(b[32..36].try_into().unwrap()) })
    }

    /// Lit le pied et la description d'un fichier (None : ce n'est pas un fichier TAMGA).
    pub fn read<R: Read + Seek>(r: &mut R) -> std::io::Result<Option<(Footer, Manifest)>> {
        let len = r.seek(SeekFrom::End(0))?;
        if len < FOOTER_LEN {
            return Ok(None);
        }
        r.seek(SeekFrom::Start(len - FOOTER_LEN))?;
        let mut b = [0u8; FOOTER_LEN as usize];
        r.read_exact(&mut b)?;
        let Some(f) = Footer::from_bytes(&b) else { return Ok(None) };
        if f.manifest_offset.checked_add(f.manifest_len).map(|e| e > len).unwrap_or(true) || f.payload_offset.checked_add(f.payload_len).map(|e| e > len).unwrap_or(true) || f.manifest_len > 16 * 1024 * 1024 {
            return Ok(None);
        }
        r.seek(SeekFrom::Start(f.manifest_offset))?;
        let mut m = vec![0u8; f.manifest_len as usize];
        r.read_exact(&mut m)?;
        match serde_json::from_slice::<Manifest>(&m) {
            Ok(man) => Ok(Some((f, man))),
            Err(_) => Ok(None),
        }
    }
}

/// Partie d'un fichier (l'archive placée après le lanceur), lisible comme un fichier à part.
pub struct Slice<R> {
    inner: R,
    start: u64,
    len: u64,
    pos: u64,
}

impl<R: Read + Seek> Slice<R> {
    pub fn new(mut inner: R, start: u64, len: u64) -> std::io::Result<Self> {
        inner.seek(SeekFrom::Start(start))?;
        Ok(Slice { inner, start, len, pos: 0 })
    }
}

impl<R: Read + Seek> Read for Slice<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let left = self.len.saturating_sub(self.pos);
        if left == 0 {
            return Ok(0);
        }
        let n = (buf.len() as u64).min(left) as usize;
        let got = self.inner.read(&mut buf[..n])?;
        self.pos += got as u64;
        Ok(got)
    }
}

impl<R: Read + Seek> Seek for Slice<R> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let p: i128 = match to {
            SeekFrom::Start(o) => o as i128,
            SeekFrom::End(o) => self.len as i128 + o as i128,
            SeekFrom::Current(o) => self.pos as i128 + o as i128,
        };
        if p < 0 {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "position négative"));
        }
        self.pos = p as u64;
        self.inner.seek(SeekFrom::Start(self.start + self.pos))?;
        Ok(self.pos)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn footer_roundtrip() {
        let f = Footer { payload_offset: 1000, payload_len: 20, manifest_offset: 1020, manifest_len: 30, format: FORMAT };
        assert_eq!(Footer::from_bytes(&f.to_bytes()), Some(f));
        let man = Manifest { format: FORMAT, kind: Some(Kind::Setup), id: "x".into(), name: "X".into(), version: "1".into(), launch: Launch { exe: "x.exe".into(), ..Default::default() }, ..Default::default() };
        let mut data = vec![0u8; 1000];
        data.extend(b"PAYLOADPAYLOADPAYLO!");
        let mj = serde_json::to_vec(&man).unwrap();
        let f = Footer { payload_offset: 1000, payload_len: 20, manifest_offset: 1020, manifest_len: mj.len() as u64, format: FORMAT };
        data.extend(&mj);
        data.extend(f.to_bytes());
        let mut c = std::io::Cursor::new(data.clone());
        let (f2, m2) = Footer::read(&mut c).unwrap().unwrap();
        assert_eq!(f2, f);
        assert_eq!(m2.name, "X");
        let mut s = Slice::new(std::io::Cursor::new(data), 1000, 20).unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        assert_eq!(out, "PAYLOADPAYLOADPAYLO!");
        assert!(Footer::read(&mut std::io::Cursor::new(vec![1u8; 100])).unwrap().is_none());
    }
}
