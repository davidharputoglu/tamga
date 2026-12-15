//! TamgaPort : avant et après le lancement d'un programme portable.
//! TamgaPort: what happens before and after a portable program runs.
//!
//! Avant : ce que l'ordinateur a déjà sous les mêmes noms (dossiers de données, clés du registre)
//! est mis de côté ; les réglages de la clé USB sont posés à leur place.
//! Après : les réglages (y compris ceux que le programme vient de créer) retournent sur la clé,
//! puis l'ordinateur retrouve ce qui avait été mis de côté. Si le lancement précédent a été
//! interrompu (clé retirée, ordinateur éteint), la fin est faite au lancement suivant.
//!
//! Le registre passe par reg.exe (export, import, suppression) : voir [`Registry`].

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use tamga_sfx::port::{self, Base, DataDir, PortApp, APP_FILE, REG_FILE};

/// Clés de l'ordinateur (HKLM) : seulement en administrateur.
pub const REG_FILE_MACHINE: &str = "registre-machine.reg";
const SESSION: &str = "session.json";

/// Accès au registre (reg.exe sous Windows ; un faux registre pour les tests).
pub trait Registry {
    fn exists(&self, key: &str) -> bool;
    /// Écrit la clé et tout ce qu'elle contient dans un fichier .reg.
    fn export(&self, key: &str, file: &Path) -> bool;
    fn import(&self, file: &Path) -> bool;
    fn delete(&self, key: &str) -> bool;
    /// Sous-clés directes (chemins complets).
    fn subkeys(&self, key: &str) -> Vec<String>;
}

/// Dossiers de cet ordinateur.
#[derive(Clone, Debug)]
pub struct Places {
    pub bases: BTreeMap<Base, PathBuf>,
    /// Où mettre de côté ce que l'ordinateur avait (« %TEMP% »).
    pub temp: PathBuf,
}

/// Ce qui a été fait au lancement, pour le défaire après (gardé dans session.json).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Session {
    /// Dossiers de données de l'ordinateur mis de côté (copie de sauvegarde → leur place).
    pub moved: Vec<(PathBuf, PathBuf)>,
    /// Clés du registre de l'ordinateur mises de côté (fichiers .reg).
    pub reg_backups: Vec<PathBuf>,
    /// Noms présents avant le lancement : dossiers du premier niveau, clés de HKCU\Software.
    pub before_dirs: BTreeMap<Base, BTreeSet<String>>,
    pub before_keys: BTreeSet<String>,
    pub admin: bool,
}

fn rd_names(p: &Path) -> BTreeSet<String> {
    std::fs::read_dir(p).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default()
}

/// Copie un dossier (remplace ce qui existe).
pub fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)?.flatten() {
        let p = e.path();
        let dst = to.join(e.file_name());
        let ft = e.file_type()?;
        if ft.is_dir() {
            copy_dir(&p, &dst)?;
        } else if ft.is_file() {
            std::fs::copy(&p, &dst)?;
        }
    }
    Ok(())
}

/// Déplace un dossier (renommage, sinon copie puis suppression).
fn move_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    copy_dir(from, to)?;
    std::fs::remove_dir_all(from)
}

/// Dossier de travail de ce programme sur cet ordinateur (mise de côté, session en cours).
pub fn work_dir(places: &Places, app_dir: &Path) -> PathBuf {
    let id = app_dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    places.temp.join(port::NAME).join(port::folder_name(&id))
}

pub fn read_app(app_dir: &Path) -> Result<PortApp, String> {
    let b = std::fs::read(app_dir.join(APP_FILE)).map_err(|e| format!("{} : {e}", app_dir.join(APP_FILE).display()))?;
    serde_json::from_slice(&b).map_err(|e| format!("{APP_FILE} : {e}"))
}

fn write_app(app_dir: &Path, app: &PortApp) {
    if let Ok(b) = serde_json::to_vec_pretty(app) {
        let _ = std::fs::write(app_dir.join(APP_FILE), b);
    }
}

fn keys_for(app: &PortApp, admin: bool) -> Vec<String> {
    app.registry.iter().filter(|k| k.starts_with("HKCU") || admin).cloned().collect()
}

fn read_text(p: &Path) -> Option<String> {
    std::fs::read(p).ok().map(|b| reg_text(&b))
}

/// Texte d'un .reg (UTF-16 avec BOM comme reg.exe l'écrit, ou UTF-8).
pub fn reg_text(b: &[u8]) -> String {
    if b.len() >= 2 && b[0] == 0xFF && b[1] == 0xFE {
        let u: Vec<u16> = b[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&u)
    } else {
        String::from_utf8_lossy(b).trim_start_matches('\u{feff}').to_string()
    }
}

pub fn reg_bytes(text: &str) -> Vec<u8> {
    let mut v = vec![0xFF, 0xFE];
    for u in text.encode_utf16() {
        v.extend_from_slice(&u.to_le_bytes());
    }
    v
}

fn merge_reg(parts: &[String]) -> String {
    let mut out = String::from("Windows Registry Editor Version 5.00\r\n");
    for p in parts {
        let body = p.trim_start_matches('\u{feff}');
        let body = body.strip_prefix("Windows Registry Editor Version 5.00").unwrap_or(body);
        out.push_str("\r\n");
        out.push_str(body.trim_matches(['\r', '\n']));
        out.push_str("\r\n");
    }
    out
}

/// Avant le lancement. Retourne la session (déjà enregistrée dans le dossier de travail).
pub fn prepare(app_dir: &Path, places: &Places, reg: &dyn Registry, admin: bool) -> Result<Session, String> {
    let work = work_dir(places, app_dir);
    // Lancement précédent interrompu : on le termine d'abord.
    if work.join(SESSION).exists() {
        finish(app_dir, places, reg)?;
    }
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| format!("{} : {e}", work.display()))?;
    let app = read_app(app_dir)?;
    let mut s = Session { admin, ..Default::default() };
    for (b, p) in &places.bases {
        s.before_dirs.insert(*b, rd_names(p));
    }
    s.before_keys = reg.subkeys("HKCU\\Software").into_iter().collect();
    // Enregistrée tout de suite : si le lancement s'arrête en route, la fin saura quoi défaire.
    save_session(&work, &s)?;
    // Dossiers de données : ceux de l'ordinateur de côté, ceux de la clé à leur place.
    for (i, d) in app.data.iter().enumerate() {
        if d.base == Base::ProgramData && !admin {
            continue;
        }
        let Some(base) = places.bases.get(&d.base) else { continue };
        let target = base.join(&d.rel);
        if target.exists() {
            let keep = work.join(format!("dossier-{i}"));
            move_dir(&target, &keep).map_err(|e| format!("{} : {e}", target.display()))?;
            s.moved.push((keep, target.clone()));
            save_session(&work, &s)?;
        }
        let from = app_dir.join("Data").join(d.base.env()).join(&d.rel);
        if from.is_dir() {
            copy_dir(&from, &target).map_err(|e| format!("{} : {e}", target.display()))?;
        }
    }
    // Registre : les clés de l'ordinateur de côté, celles de la clé à leur place.
    for (i, k) in keys_for(&app, admin).iter().enumerate() {
        if reg.exists(k) {
            let f = work.join(format!("registre-{i}.reg"));
            if !reg.export(k, &f) {
                return Err(format!("reg export {k}"));
            }
            reg.delete(k);
            s.reg_backups.push(f);
            save_session(&work, &s)?;
        }
    }
    let app_files = app_dir.join("App");
    for (file, needs_admin) in [(REG_FILE, false), (REG_FILE_MACHINE, true)] {
        if needs_admin && !admin {
            continue;
        }
        if let Some(text) = read_text(&app_dir.join("Data").join(file)) {
            let f = work.join(format!("pose-{file}"));
            std::fs::write(&f, reg_bytes(&port::unmark_app_dir(&text, &app_files.to_string_lossy()))).map_err(|e| e.to_string())?;
            reg.import(&f);
        }
    }
    save_session(&work, &s)?;
    Ok(s)
}

fn save_session(work: &Path, s: &Session) -> Result<(), String> {
    std::fs::write(work.join(SESSION), serde_json::to_vec(s).map_err(|e| e.to_string())?).map_err(|e| format!("{} : {e}", work.display()))
}

/// Après le lancement (ou au lancement suivant, si celui-ci a été interrompu).
pub fn finish(app_dir: &Path, places: &Places, reg: &dyn Registry) -> Result<(), String> {
    let work = work_dir(places, app_dir);
    let s: Session = match std::fs::read(work.join(SESSION)) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| e.to_string())?,
        Err(_) => return Ok(()),
    };
    let mut app = read_app(app_dir)?;
    // Ce que le programme a créé en tournant, s'il porte son nom : à lui aussi.
    let mut changed = false;
    for (b, p) in &places.bases {
        if *b == Base::ProgramData && !s.admin {
            continue;
        }
        let before = s.before_dirs.get(b).cloned().unwrap_or_default();
        for n in rd_names(p).difference(&before) {
            let d = DataDir { base: *b, rel: n.clone() };
            if port::belongs(n, &app.tokens) && !app.data.contains(&d) {
                app.data.push(d);
                changed = true;
            }
        }
    }
    for k in reg.subkeys("HKCU\\Software") {
        let last = k.rsplit('\\').next().unwrap_or(&k).to_string();
        if !s.before_keys.contains(&k) && port::belongs(&last, &app.tokens) && !app.registry.contains(&k) {
            app.registry.push(k);
            changed = true;
        }
    }
    if changed {
        write_app(app_dir, &app);
    }
    // Données : sur la clé (en remplaçant l'ancienne copie), puis enlevées de l'ordinateur.
    for d in &app.data {
        if d.base == Base::ProgramData && !s.admin {
            continue;
        }
        let Some(base) = places.bases.get(&d.base) else { continue };
        let on_pc = base.join(&d.rel);
        if !on_pc.is_dir() {
            continue;
        }
        let dest = app_dir.join("Data").join(d.base.env()).join(&d.rel);
        let fresh = dest.with_extension("tamgaport-nouveau");
        let _ = std::fs::remove_dir_all(&fresh);
        copy_dir(&on_pc, &fresh).map_err(|e| format!("{} : {e}", fresh.display()))?;
        let _ = std::fs::remove_dir_all(&dest);
        std::fs::rename(&fresh, &dest).map_err(|e| format!("{} : {e}", dest.display()))?;
        std::fs::remove_dir_all(&on_pc).map_err(|e| format!("{} : {e}", on_pc.display()))?;
    }
    // Registre : sur la clé, puis enlevé de l'ordinateur.
    let app_files = app_dir.join("App");
    let keys = keys_for(&app, s.admin);
    for (file, machine) in [(REG_FILE, false), (REG_FILE_MACHINE, true)] {
        if machine && !s.admin {
            continue;
        }
        let mine: Vec<&String> = keys.iter().filter(|k| k.starts_with("HKLM") == machine).collect();
        let mut parts = Vec::new();
        for (i, k) in mine.iter().enumerate() {
            if !reg.exists(k) {
                continue;
            }
            let f = work.join(format!("retour-{}-{i}.reg", if machine { "m" } else { "u" }));
            if reg.export(k, &f) {
                if let Some(t) = read_text(&f) {
                    parts.push(t);
                }
            }
            reg.delete(k);
        }
        if !parts.is_empty() {
            let text = port::mark_app_dir(&merge_reg(&parts), &app_files.to_string_lossy());
            std::fs::create_dir_all(app_dir.join("Data")).map_err(|e| e.to_string())?;
            std::fs::write(app_dir.join("Data").join(file), reg_bytes(&text)).map_err(|e| e.to_string())?;
        }
    }
    // Ce que l'ordinateur avait : remis à sa place.
    for (keep, target) in &s.moved {
        if keep.exists() {
            move_dir(keep, target).map_err(|e| format!("{} : {e}", target.display()))?;
        }
    }
    for f in &s.reg_backups {
        reg.import(f);
    }
    let _ = std::fs::remove_dir_all(&work);
    Ok(())
}

/// Programmes portables à côté du menu.
pub fn apps(root: &Path) -> Vec<(PathBuf, PortApp)> {
    let mut out: Vec<(PathBuf, PortApp)> = std::fs::read_dir(root.join(port::NAME))
        .map(|rd| rd.flatten().filter_map(|e| read_app(&e.path()).ok().map(|a| (e.path(), a))).collect())
        .unwrap_or_default();
    out.sort_by(|a, b| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Faux registre : clé → contenu (texte), comme le ferait reg.exe.
    #[derive(Default)]
    struct FakeReg {
        keys: RefCell<BTreeMap<String, String>>,
    }

    impl Registry for FakeReg {
        fn exists(&self, key: &str) -> bool {
            self.keys.borrow().contains_key(key)
        }
        fn export(&self, key: &str, file: &Path) -> bool {
            let Some(v) = self.keys.borrow().get(key).cloned() else { return false };
            let text = format!("Windows Registry Editor Version 5.00\r\n\r\n[{key}]\r\n{v}\r\n");
            std::fs::write(file, reg_bytes(&text)).is_ok()
        }
        fn import(&self, file: &Path) -> bool {
            let t = reg_text(&std::fs::read(file).unwrap());
            let mut cur: Option<String> = None;
            for l in t.lines() {
                if let Some(k) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                    cur = Some(k.to_string());
                    self.keys.borrow_mut().entry(k.to_string()).or_default();
                } else if let (Some(k), false) = (&cur, l.trim().is_empty()) {
                    self.keys.borrow_mut().insert(k.clone(), l.to_string());
                }
            }
            true
        }
        fn delete(&self, key: &str) -> bool {
            self.keys.borrow_mut().remove(key).is_some()
        }
        fn subkeys(&self, key: &str) -> Vec<String> {
            self.keys.borrow().keys().filter(|k| k.starts_with(&format!("{key}\\")) && !k[key.len() + 1..].contains('\\')).cloned().collect()
        }
    }

    fn setup() -> (tempfile::TempDir, PathBuf, Places) {
        let t = tempfile::tempdir().unwrap();
        let stick = t.path().join("cle");
        let app_dir = stick.join(port::NAME).join("Compteur");
        std::fs::create_dir_all(app_dir.join("App")).unwrap();
        std::fs::create_dir_all(app_dir.join("Data").join("APPDATA").join("Compteur")).unwrap();
        std::fs::write(app_dir.join("Data/APPDATA/Compteur/compte.txt"), "3").unwrap();
        let reg = "Windows Registry Editor Version 5.00\r\n\r\n[HKCU\\Software\\Compteur]\r\n\"Chemin\"=\"%TAMGAPORT_APP%\\\\compteur.exe\"\r\n";
        std::fs::write(app_dir.join("Data").join(REG_FILE), reg_bytes(reg)).unwrap();
        let app = PortApp {
            format: 1,
            name: "Compteur".into(),
            exe: "compteur.exe".into(),
            install_dir: "C:\\Program Files\\Compteur".into(),
            data: vec![DataDir { base: Base::AppData, rel: "Compteur".into() }],
            registry: vec!["HKCU\\Software\\Compteur".into()],
            tokens: port::tokens_of(&["Compteur"]),
            ..Default::default()
        };
        write_app(&app_dir, &app);
        let mut bases = BTreeMap::new();
        for b in Base::all() {
            let p = t.path().join("pc").join(b.env());
            std::fs::create_dir_all(&p).unwrap();
            bases.insert(b, p);
        }
        let places = Places { bases, temp: t.path().join("pc").join("TEMP") };
        (t, app_dir, places)
    }

    /// Lancement : les réglages de la clé sont posés, ceux du PC mis de côté puis rendus ; ce que le
    /// programme a changé et créé revient sur la clé ; le PC retrouve son état d'avant.
    #[test]
    fn launch_and_back() {
        let (_t, app_dir, places) = setup();
        let reg = FakeReg::default();
        // Le PC avait déjà ses propres réglages sous le même nom.
        let pc_data = places.bases[&Base::AppData].join("Compteur");
        std::fs::create_dir_all(&pc_data).unwrap();
        std::fs::write(pc_data.join("compte.txt"), "PC").unwrap();
        reg.keys.borrow_mut().insert("HKCU\\Software\\Compteur".into(), "\"Chemin\"=\"pc\"".into());
        reg.keys.borrow_mut().insert("HKCU\\Software\\Autre".into(), "\"x\"=\"1\"".into());

        prepare(&app_dir, &places, &reg, false).unwrap();
        assert_eq!(std::fs::read_to_string(pc_data.join("compte.txt")).unwrap(), "3");
        let v = reg.keys.borrow()["HKCU\\Software\\Compteur"].clone();
        assert!(v.contains("App\\\\compteur.exe") && v.contains("Compteur") && !v.contains("TAMGAPORT"), "{v}");

        // Le programme tourne : il change son compte et crée de nouvelles données à son nom.
        std::fs::write(pc_data.join("compte.txt"), "4").unwrap();
        std::fs::create_dir_all(places.bases[&Base::LocalAppData].join("Compteur Cache")).unwrap();
        std::fs::create_dir_all(places.bases[&Base::LocalAppData].join("Sans rapport")).unwrap();
        reg.keys.borrow_mut().insert("HKCU\\Software\\Compteur".into(), "\"Compte\"=dword:00000004".into());
        reg.keys.borrow_mut().insert("HKCU\\Software\\CompteurPlus".into(), "\"y\"=\"2\"".into());

        finish(&app_dir, &places, &reg).unwrap();
        // Sur la clé : le nouveau compte, les nouvelles données et la nouvelle clé.
        assert_eq!(std::fs::read_to_string(app_dir.join("Data/APPDATA/Compteur/compte.txt")).unwrap(), "4");
        assert!(app_dir.join("Data/LOCALAPPDATA/Compteur Cache").is_dir());
        let stick_reg = reg_text(&std::fs::read(app_dir.join("Data").join(REG_FILE)).unwrap());
        assert!(stick_reg.contains("Compte\"=dword:00000004") && stick_reg.contains("CompteurPlus"), "{stick_reg}");
        let app = read_app(&app_dir).unwrap();
        assert!(app.registry.contains(&"HKCU\\Software\\CompteurPlus".to_string()));
        // Sur le PC : ses propres réglages, rien du programme portable, le reste intact.
        assert_eq!(std::fs::read_to_string(pc_data.join("compte.txt")).unwrap(), "PC");
        assert!(!places.bases[&Base::LocalAppData].join("Compteur Cache").exists());
        assert!(places.bases[&Base::LocalAppData].join("Sans rapport").exists());
        assert_eq!(reg.keys.borrow()["HKCU\\Software\\Compteur"], "\"Chemin\"=\"pc\"");
        assert!(!reg.keys.borrow().contains_key("HKCU\\Software\\CompteurPlus"));
        assert!(reg.keys.borrow().contains_key("HKCU\\Software\\Autre"));
        assert!(!work_dir(&places, &app_dir).exists());
    }

    /// Lancement interrompu (clé retirée, coupure) : le suivant termine d'abord le précédent.
    #[test]
    fn interrupted_session() {
        let (_t, app_dir, places) = setup();
        let reg = FakeReg::default();
        prepare(&app_dir, &places, &reg, false).unwrap();
        std::fs::write(places.bases[&Base::AppData].join("Compteur/compte.txt"), "5").unwrap();
        // Pas de finish : nouveau lancement.
        prepare(&app_dir, &places, &reg, false).unwrap();
        assert_eq!(std::fs::read_to_string(app_dir.join("Data/APPDATA/Compteur/compte.txt")).unwrap(), "5");
        assert_eq!(std::fs::read_to_string(places.bases[&Base::AppData].join("Compteur/compte.txt")).unwrap(), "5");
        finish(&app_dir, &places, &reg).unwrap();
        assert!(!places.bases[&Base::AppData].join("Compteur").exists());
        assert!(reg.keys.borrow().is_empty());
    }

    #[test]
    fn list() {
        let (t, _app_dir, _places) = setup();
        let a = apps(&t.path().join("cle"));
        assert_eq!(a.len(), 1);
        assert_eq!(a[0].1.name, "Compteur");
    }
}
