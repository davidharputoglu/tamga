//! TamgaPort : programmes rendus portables par TAMGA, sur une clé USB.
//! TamgaPort: programs made portable by TAMGA, on a USB stick.
//!
//! Sur la clé :
//!   TamgaPort.exe                      le menu (et le lanceur) ;
//!   TamgaPort\<Programme>\
//!     tamgaport.json                   la description ([`PortApp`]) ;
//!     App\…                            les fichiers du programme (son dossier d'installation) ;
//!     Data\APPDATA\<dossier>\…         ses réglages, rangés comme dans Windows ;
//!     Data\registre.reg                ses clés du registre (texte de reg.exe).
//!
//! Au lancement, réglages et clés sont posés sur l'ordinateur ; quand le programme se ferme, ils
//! reviennent sur la clé et l'ordinateur retrouve son état d'avant.

use serde::{Deserialize, Serialize};

/// Nom de TamgaPort (provisoire, choisi par l'auteur : il ne se change qu'ici).
pub const NAME: &str = "TamgaPort";

/// Fichier de description d'un programme portable.
pub const APP_FILE: &str = "tamgaport.json";
/// Clés du registre d'un programme portable (format de « reg export »).
pub const REG_FILE: &str = "registre.reg";
/// Marque dans les valeurs du registre : le dossier du programme sur la clé (il change d'un
/// ordinateur à l'autre, la lettre de la clé aussi).
pub const APP_MARK: &str = "%TAMGAPORT_APP%";

/// Nom du menu sur la clé : « TamgaPort.exe ».
pub fn exe_name() -> String {
    format!("{NAME}.exe")
}

/// Dossier connu de Windows où un programme range ses données.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Base {
    /// %APPDATA% (Roaming).
    AppData,
    /// %LOCALAPPDATA%.
    LocalAppData,
    /// %PROGRAMDATA% (pour tous les utilisateurs : seulement en administrateur).
    ProgramData,
}

impl Base {
    pub fn env(self) -> &'static str {
        match self {
            Base::AppData => "APPDATA",
            Base::LocalAppData => "LOCALAPPDATA",
            Base::ProgramData => "PROGRAMDATA",
        }
    }

    pub fn all() -> [Base; 3] {
        [Base::AppData, Base::LocalAppData, Base::ProgramData]
    }
}

/// Dossier de données d'un programme : « %APPDATA%\Notepad++ ».
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct DataDir {
    pub base: Base,
    /// Chemin sous ce dossier, avec « \ » : « Notepad++ » ou « Vendor\Programme ».
    pub rel: String,
}

/// Description d'un programme portable (tamgaport.json).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PortApp {
    pub format: u32,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub publisher: String,
    /// Programme à lancer, relatif au dossier App : « 7zFM.exe ».
    pub exe: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// Autres programmes du dossier, proposés aussi par le menu (« 7z.exe »…).
    #[serde(default)]
    pub others: Vec<String>,
    /// Dossier où le programme était installé (« C:\Program Files\7-Zip ») : dans le registre, il
    /// est remplacé par celui de la clé.
    #[serde(default)]
    pub install_dir: String,
    /// Dossiers de données gérés.
    #[serde(default)]
    pub data: Vec<DataDir>,
    /// Clés du registre gérées : « HKCU\Software\7-Zip », « HKLM\SOFTWARE\7-Zip ».
    #[serde(default)]
    pub registry: Vec<String>,
    /// Mots qui reconnaissent les données que le programme crée en tournant (nom, éditeur…).
    #[serde(default)]
    pub tokens: Vec<String>,
}

/// Mots d'au moins trois lettres d'un nom (« Notepad++ 8.6 (64-bit) » → notepad, bit).
pub fn tokens_of(texts: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for t in texts {
        let base = t.rsplit(['\\', '/']).next().unwrap_or(t);
        let base = base.strip_suffix(".exe").or_else(|| base.strip_suffix(".EXE")).unwrap_or(base);
        for w in base.split(|c: char| !c.is_alphanumeric()) {
            let w = w.to_lowercase();
            let common = ["bit", "x64", "x86", "setup", "the", "and", "inc", "ltd", "gmbh", "corporation", "software", "program", "app", "version", "portable"];
            if w.chars().count() >= 3 && !w.chars().all(|c| c.is_ascii_digit()) && !common.contains(&w.as_str()) && !out.contains(&w) {
                out.push(w);
            }
        }
    }
    out
}

/// Le nom d'un dossier ou d'une clé créé pendant que le programme tournait est-il à lui ?
pub fn belongs(name: &str, tokens: &[String]) -> bool {
    let n = name.to_lowercase();
    !is_noise(name) && tokens.iter().any(|t| n.contains(t.as_str()))
}

/// Dossiers et clés de Windows lui-même, jamais pris pour ceux d'un programme.
pub fn is_noise(name: &str) -> bool {
    let n = name.trim().to_lowercase();
    const NOISE: &[&str] = &[
        "microsoft", "windows", "classes", "policies", "wow6432node", "clients", "registeredapplications", "temp", "tamga", "packages",
        "connecteddevicesplatform", "comms", "d3dscache", "crashdumps", "programs", "nvidia", "intel", "amd", "package cache", "usoshared",
        "regid.1991-06.com.microsoft", "ssh", "softwaredistribution", "appmodel", "openssh",
    ];
    n.is_empty() || NOISE.contains(&n.as_str()) || n.starts_with("microsoft.") || n.starts_with("{")
}

/// Remplace le dossier d'installation d'origine par [`APP_MARK`] dans le texte d'un « reg export »,
/// où les « \ » sont doublés (« C:\\Program Files\\7-Zip »). Sans tenir compte des majuscules.
pub fn mark_app_dir(reg_text: &str, install_dir: &str) -> String {
    let dir = install_dir.trim_end_matches('\\');
    if dir.len() < 4 {
        return reg_text.to_string();
    }
    let escaped = dir.replace('\\', "\\\\");
    replace_ci(&replace_ci(reg_text, &escaped, APP_MARK), dir, APP_MARK)
}

/// L'inverse : [`APP_MARK`] devient le dossier du programme sur cet ordinateur (« E:\TamgaPort\7-Zip\App »).
pub fn unmark_app_dir(reg_text: &str, app_dir: &str) -> String {
    reg_text.replace(APP_MARK, &app_dir.trim_end_matches('\\').replace('\\', "\\\\"))
}

fn replace_ci(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return text.to_string();
    }
    let lower = text.to_lowercase();
    let f = from.to_lowercase();
    // Les minuscules gardent la même taille pour l'ASCII ; sinon, pas de remplacement risqué.
    if lower.len() != text.len() || f.len() != from.len() {
        return text.replace(from, to);
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(p) = lower[i..].find(&f) {
        out.push_str(&text[i..i + p]);
        out.push_str(to);
        i += p + f.len();
    }
    out.push_str(&text[i..]);
    out
}

/// Nom de dossier sans caractère interdit par Windows : « 7-Zip 24.08 (x64) » → « 7-Zip 24.08 (x64) ».
pub fn folder_name(name: &str) -> String {
    let s: String = name.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    let s = s.trim().trim_end_matches('.').to_string();
    if s.is_empty() {
        "Programme".into()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_and_belongs() {
        let t = tokens_of(&["Notepad++ 8.6 (64-bit)", "Don Ho", "notepad++.exe"]);
        assert!(t.contains(&"notepad".to_string()) && t.contains(&"don".to_string()));
        assert!(!t.contains(&"bit".to_string()) && !t.iter().any(|w| w == "8"));
        assert!(belongs("Notepad++", &t));
        assert!(!belongs("Microsoft", &t) && belongs("Mozilla", &tokens_of(&["Mozilla Firefox"])));
        assert!(!belongs("Spotify", &t));
        assert!(is_noise("{1234-ABCD}") && is_noise("Microsoft.Windows.Search") && !is_noise("7-Zip"));
    }

    #[test]
    fn app_dir_in_registry() {
        let reg = "Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER\\Software\\7-Zip\\FM]\r\n\"Path\"=\"C:\\\\Program Files\\\\7-Zip\\\\7z.dll\"\r\n\"Other\"=\"c:\\\\program files\\\\7-zip\"\r\n";
        let m = mark_app_dir(reg, "C:\\Program Files\\7-Zip\\");
        assert!(m.contains("\"Path\"=\"%TAMGAPORT_APP%\\\\7z.dll\""), "{m}");
        assert!(m.contains("\"Other\"=\"%TAMGAPORT_APP%\""), "{m}");
        let back = unmark_app_dir(&m, "E:\\TamgaPort\\7-Zip\\App");
        assert!(back.contains("\"Path\"=\"E:\\\\TamgaPort\\\\7-Zip\\\\App\\\\7z.dll\""), "{back}");
        // Un dossier trop court (« C:\ ») n'est jamais remplacé.
        assert_eq!(mark_app_dir(reg, "C:\\"), reg);
    }

    #[test]
    fn names() {
        assert_eq!(exe_name(), "TamgaPort.exe");
        assert_eq!(folder_name("Jeu: édition « spéciale »?"), "Jeu_ édition « spéciale »_");
        assert_eq!(folder_name("  "), "Programme");
        let a = PortApp { format: 1, name: "7-Zip".into(), exe: "7zFM.exe".into(), data: vec![DataDir { base: Base::AppData, rel: "7-Zip".into() }], ..Default::default() };
        let j = serde_json::to_string(&a).unwrap();
        assert!(j.contains("\"base\":\"APPDATA\""), "{j}");
        let b: PortApp = serde_json::from_str(&j).unwrap();
        assert_eq!(b.data[0].base.env(), "APPDATA");
    }
}
