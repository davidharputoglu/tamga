//! TAMGA — pont entre l'interface (HTML/JS) et le moteur Rust `tamga-core`.
//! TAMGA — bridge between the web UI and the `tamga-core` engine.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tamga_core::convert::{self, Analysis, ConvertOptions, ConvertResult, MetaOverride};
use tamga_core::deps::{self, DepItem, TargetDistro};
use tamga_core::distro::SystemInfo;
use tamga_core::elf::ElfInfo;
use tamga_core::model::{Format, Package};
use tauri::State;

/// Paquet actuellement ouvert dans l'interface.
struct Session {
    pkg: Package,
    elf: ElfInfo,
    source: PathBuf,
}

#[derive(Default)]
struct AppState {
    session: Mutex<Option<Arc<Session>>>,
    system: Mutex<Option<SystemInfo>>,
    /// Dernière recherche de nouvelle version.
    update: Mutex<Option<tamga_core::update::Check>>,
    /// Paquets trouvés pour « installer plusieurs paquets d'un coup » (avec leur dossier temporaire).
    multi: Mutex<Option<Arc<tamga_core::multi::Gathered>>>,
}

/* ------------------------------------------------------------------ TamgaPort (Windows) */

/// Nom de TamgaPort (une seule source : tamga_sfx::port::NAME).
#[tauri::command]
fn port_name() -> String {
    tamga_core::port::NAME.to_string()
}

/// Étape 1 : note l'état de Windows avant l'installation du programme.
#[tauri::command]
async fn port_start() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(|| tamga_core::port::start().map_err(err_string)).await.map_err(|e| e.to_string())?
}

/// Étape 3 : ce qui est apparu depuis l'étape 1 (le programme installé).
#[tauri::command]
async fn port_finish() -> Result<tamga_core::port::Found, String> {
    tauri::async_runtime::spawn_blocking(|| tamga_core::port::finish().map_err(err_string)).await.map_err(|e| e.to_string())?
}

/// Range le programme sur la clé (avec le menu TamgaPort.exe). Retourne son dossier.
#[tauri::command]
async fn port_build(found: tamga_core::port::Found, choices: tamga_core::port::Choices) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::port::build(&found, &choices, &|_, d| tamga_core::vlog!("tamgaport", "{d}")).map(|p| p.to_string_lossy().to_string()).map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn err_string(e: anyhow::Error) -> String {
    let s = format!("{e:#}");
    tamga_core::vlog!("erreur", "{s}");
    s
}

fn system(state: &AppState) -> SystemInfo {
    let mut s = state.system.lock().unwrap();
    if s.is_none() {
        *s = Some(SystemInfo::detect());
    }
    s.clone().unwrap()
}

fn current(state: &AppState) -> Result<Arc<Session>, String> {
    state.session.lock().unwrap().clone().ok_or_else(|| "err.no_package".to_string())
}

/// Informations sur la machine (distribution, famille, glibc…).
#[tauri::command]
async fn system_info(state: State<'_, AppState>) -> Result<SystemInfo, String> {
    Ok(system(&state))
}

/// Ouvre et analyse un paquet.
#[tauri::command]
async fn analyze(path: String, allow_installer: Option<bool>, app: tauri::AppHandle, state: State<'_, AppState>) -> Result<Analysis, String> {
    use tauri::Emitter;
    // Libère l'ancien paquet (et son dossier temporaire) avant d'en ouvrir un autre.
    *state.session.lock().unwrap() = None;
    tamga_core::vlog!("interface", "ouverture du fichier {path}");
    let p = PathBuf::from(&path);
    let (session, analysis) = tauri::async_runtime::spawn_blocking(move || -> Result<(Session, Analysis), String> {
        let progress: tamga_core::repos::Progress = Arc::new(move |key: &str, detail: &str| {
            let _ = app.emit("bundle-progress", serde_json::json!({ "key": key, "detail": detail }));
        });
        let lo = convert::LoadOptions { allow_installer: allow_installer.unwrap_or(false), progress: Some(progress), ..Default::default() };
        let pkg = convert::load_with(&p, &lo).map_err(err_string)?;
        let (analysis, elf) = convert::analyze(&pkg, &p);
        Ok((Session { pkg, elf, source: p }, analysis))
    })
    .await
    .map_err(|e| e.to_string())??;
    *state.session.lock().unwrap() = Some(Arc::new(session));
    Ok(analysis)
}

/// Logiciels installés sur cet ordinateur (dpkg, rpm ou pacman).
#[tauri::command]
async fn installed_list() -> Result<tamga_core::installed::InstalledList, String> {
    tauri::async_runtime::spawn_blocking(|| tamga_core::installed::list().map_err(err_string))
        .await
        .map_err(|e| e.to_string())?
}

/// Ouvre un logiciel installé comme un paquet : ses fichiers sont copiés depuis le disque,
/// et il peut ensuite être converti vers tous les formats (son format d'origine compris).
#[tauri::command]
async fn analyze_installed(id: String, state: State<'_, AppState>) -> Result<Analysis, String> {
    *state.session.lock().unwrap() = None;
    tamga_core::vlog!("interface", "logiciel installé à refaire : {id}");
    let (session, analysis) = tauri::async_runtime::spawn_blocking(move || -> Result<(Session, Analysis), String> {
        let pkg = tamga_core::installed::load(&id).map_err(err_string)?;
        // Chemin « fictif » : le dossier proposé pour enregistrer (Téléchargements).
        let pseudo = tamga_core::installed::default_dir().join(format!("{}.installed", pkg.meta.name));
        let (mut analysis, elf) = convert::analyze(&pkg, &pseudo);
        analysis.source_kind = "installed".into();
        analysis.targets = Format::all().to_vec();
        analysis.file_name = pkg.meta.name.clone();
        analysis.file_size = analysis.installed_size;
        Ok((Session { pkg, elf, source: pseudo }, analysis))
    })
    .await
    .map_err(|e| e.to_string())??;
    *state.session.lock().unwrap() = Some(Arc::new(session));
    Ok(analysis)
}

/// Ouvre un paquet fait par TAMGA (dossier de programme, installation capturée) comme un paquet lu.
fn open_made(pkg: Package, kind: &str, state: &State<'_, AppState>) -> Analysis {
    // Chemin « fictif » : le dossier proposé pour enregistrer (Téléchargements).
    let pseudo = tamga_core::installed::default_dir().join(format!("{}.{kind}", pkg.meta.name));
    let (mut analysis, elf) = convert::analyze(&pkg, &pseudo);
    analysis.source_kind = kind.into();
    analysis.targets = Format::all().to_vec();
    analysis.file_name = pkg.meta.name.clone();
    analysis.file_size = analysis.installed_size;
    *state.session.lock().unwrap() = Some(Arc::new(Session { pkg, elf, source: pseudo }));
    analysis
}

/// Dossier d'un programme : ce que TAMGA en comprend.
#[tauri::command]
async fn folder_inspect(path: String) -> Result<tamga_core::capture::FolderInfo, String> {
    tauri::async_runtime::spawn_blocking(move || tamga_core::capture::inspect_folder(Path::new(&path)).map_err(err_string))
        .await
        .map_err(|e| e.to_string())?
}

/// Dossier d'un programme → paquet, ouvert comme un paquet lu.
#[tauri::command]
async fn folder_package(path: String, choice: tamga_core::capture::FolderChoice, state: State<'_, AppState>) -> Result<Analysis, String> {
    *state.session.lock().unwrap() = None;
    tamga_core::vlog!("interface", "paquet du dossier d'un programme : {path}");
    let pkg = tauri::async_runtime::spawn_blocking(move || tamga_core::capture::package_folder(Path::new(&path), &choice).map_err(err_string))
        .await
        .map_err(|e| e.to_string())??;
    Ok(open_made(pkg, "program", &state))
}

/// Code source ou script .sh : commandes proposées.
#[tauri::command]
async fn capture_guess(path: String) -> Result<tamga_core::capture::CaptureGuess, String> {
    tauri::async_runtime::spawn_blocking(move || tamga_core::capture::guess(Path::new(&path)).map_err(err_string))
        .await
        .map_err(|e| e.to_string())?
}

/// Code source donné par un lien (projet GitHub, GitLab, Codeberg, archive, dépôt git) : TAMGA le
/// télécharge et le dépaquette, puis le lit comme un dossier. Un dossier ou un fichier de cet
/// ordinateur est lu directement. Avancement envoyé à l'interface (« source-progress »).
#[tauri::command]
async fn source_open(input: String, app: tauri::AppHandle) -> Result<tamga_core::capture::CaptureGuess, String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || -> Result<tamga_core::capture::CaptureGuess, String> {
        let input = input.trim().to_string();
        if !tamga_core::sourcefetch::is_link(&input) {
            return tamga_core::capture::guess(Path::new(&input)).map_err(err_string);
        }
        let net = tamga_core::follow::Net::new();
        let f = tamga_core::sourcefetch::fetch(&input, &net, &|k, d| {
            let _ = app.emit("source-progress", serde_json::json!({ "key": k, "detail": d }));
        })
        .map_err(err_string)?;
        let mut g = tamga_core::capture::guess(&f.dir).map_err(err_string)?;
        // Version publiée (tag) : plus sûre que celle devinée dans le dossier téléchargé.
        if let Some(v) = f.version {
            g.version = v;
        }
        Ok(g)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// « Installer » : tout en une fois, avec un seul mot de passe (outils manquants, fabrication,
/// installation capturée, paquet pour cet ordinateur, installation). Étapes (« source-step ») et lignes
/// des commandes (« install-log ») envoyées à l'interface.
#[tauri::command]
async fn source_install(guess: tamga_core::capture::CaptureGuess, choices: tamga_core::capture::SourceChoices, app: tauri::AppHandle, state: State<'_, AppState>) -> Result<tamga_core::capture::SourceInstalled, String> {
    use tauri::Emitter;
    let sys = system(&state);
    tamga_core::vlog!("interface", "installer depuis le code source : {}", guess.workdir);
    tauri::async_runtime::spawn_blocking(move || {
        let a1 = app.clone();
        let a2 = app.clone();
        tamga_core::capture::install_from_source(
            &guess,
            &choices,
            &sys,
            tamga_core::install::Elevation::Pkexec,
            &move |k, d| {
                let _ = a1.emit("source-step", serde_json::json!({ "key": k, "detail": d }));
            },
            &move |l| {
                let _ = a2.emit("install-log", l);
            },
        )
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/* ------------------------------------------------------------------ mes AppImage */

/// Écran « Mes AppImage » : les AppImage trouvées, les dossiers regardés, le réglage de la Corbeille.
#[tauri::command]
async fn appimages_list() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let st = tamga_core::appimageupdate::load_settings();
        let items = tamga_core::appimageupdate::list(&st);
        let folders = tamga_core::appimages::folders(&st.folders);
        Ok(serde_json::json!({ "items": items, "folders": folders, "added": st.folders, "auto_remove_old": st.auto_remove_old }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Cherche les nouvelles versions (toutes, ou celles données).
#[tauri::command]
async fn appimages_check(paths: Option<Vec<String>>, state: State<'_, AppState>) -> Result<Vec<tamga_core::appimageupdate::Check>, String> {
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let st = tamga_core::appimageupdate::load_settings();
        let net = tamga_core::follow::Net::new();
        let items: Vec<_> = tamga_core::appimageupdate::list(&st).into_iter().filter(|a| paths.as_ref().map(|p| p.contains(&a.path)).unwrap_or(true)).collect();
        // La vérification en arrière-plan (toutes les 12 heures) regarde aussi les AppImage.
        if !items.is_empty() && !tamga_core::follow::scheduled() {
            let _ = tamga_core::follow::schedule(true);
        }
        // Plusieurs à la fois : chaque AppImage est lue et comparée en parallèle (4 au plus).
        let mut out = Vec::new();
        for chunk in items.chunks(4) {
            let r: Vec<_> = std::thread::scope(|sc| {
                let hs: Vec<_> = chunk.iter().map(|a| sc.spawn(|| tamga_core::appimageupdate::check(&net, a, &sys))).collect();
                hs.into_iter().filter_map(|h| h.join().ok()).collect()
            });
            out.extend(r);
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Met à jour une AppImage : téléchargement vérifié, l'ancienne gardée de côté, la nouvelle à sa place.
/// Avancement envoyé à l'interface (« appimage-progress »).
#[tauri::command]
async fn appimage_update(path: String, app: tauri::AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    use tauri::Emitter;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let st = tamga_core::appimageupdate::load_settings();
        let a = tamga_core::appimageupdate::describe(Path::new(&path), &st);
        let net = tamga_core::follow::Net::new();
        let c = tamga_core::appimageupdate::check(&net, &a, &sys);
        if c.status != "available" {
            return Err(c.error.unwrap_or_else(|| "err.appimage_nothing_new".into()));
        }
        let p2 = path.clone();
        tamga_core::appimageupdate::update(&net, &a, &c, &move |done, total| {
            let _ = app.emit("appimage-progress", serde_json::json!({ "path": p2, "done": done, "total": total }));
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Revient à l'ancienne version.
#[tauri::command]
fn appimage_restore(path: String) -> Result<(), String> {
    tamga_core::appimageupdate::restore(&path).map_err(err_string)
}

/// Met l'ancienne version à la Corbeille.
#[tauri::command]
fn appimage_remove_old(path: String) -> Result<(), String> {
    tamga_core::appimageupdate::remove_old(&path).map_err(err_string)
}

/// Lance une AppImage pour l'essayer. Si elle démarre et que le réglage le demande, son ancienne version
/// part à la Corbeille. Retourne vrai si elle a démarré.
#[tauri::command]
async fn appimage_launch(path: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<bool, String> {
        let ok = tamga_core::appimageupdate::try_launch(&path).map_err(err_string)?;
        let st = tamga_core::appimageupdate::load_settings();
        if ok && st.auto_remove_old && st.backups.contains_key(&path) {
            tamga_core::appimageupdate::remove_old(&path).map_err(err_string)?;
        }
        Ok(ok)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Dit où paraissent les mises à jour d'une AppImage qui ne le dit pas (projet GitHub).
#[tauri::command]
fn appimage_set_source(path: String, url: String) -> Result<(), String> {
    use tamga_core::appimageupdate as au;
    let repo = match tamga_core::sourcefetch::classify(&url).map_err(err_string)? {
        tamga_core::sourcefetch::Link::GitHub { repo, .. } => repo,
        _ => return Err("err.appimage_github_only".into()),
    };
    let mut st = au::load_settings();
    st.sources.insert(path, au::UpdateSource::Github { repo });
    au::save_settings(&st).map_err(err_string)
}

/// Ajoute ou retire un dossier à regarder ; réglage « l'ancienne version à la Corbeille toute seule ».
#[tauri::command]
fn appimages_settings(add_folder: Option<String>, remove_folder: Option<String>, auto_remove_old: Option<bool>) -> Result<(), String> {
    use tamga_core::appimageupdate as au;
    let mut st = au::load_settings();
    if let Some(f) = add_folder {
        let p = PathBuf::from(f);
        if !st.folders.contains(&p) {
            st.folders.push(p);
        }
    }
    if let Some(f) = remove_folder {
        st.folders.retain(|p| p != Path::new(&f));
    }
    if let Some(a) = auto_remove_old {
        st.auto_remove_old = a;
    }
    au::save_settings(&st).map_err(err_string)
}

/// Java (Gradle, Maven) : fabrique le programme et retourne le .jar obtenu (l'interface l'ouvre ensuite
/// comme un .jar). Lignes de la fabrication envoyées à l'interface (« install-log »).
#[tauri::command]
async fn capture_build_artifact(workdir: String, build: String, pattern: String, app: tauri::AppHandle) -> Result<String, String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let wd = PathBuf::from(&workdir);
        let a1 = app.clone();
        let log = move |l: String| {
            let _ = a1.emit("install-log", l);
        };
        let _ = app.emit("install-log", format!("$ {build}"));
        tamga_core::capture::build_with_deps(&wd, &build, true, tamga_core::install::Elevation::Pkexec, &log).map_err(err_string)?;
        let jar = tamga_core::capture::find_artifact(&wd, &pattern).map_err(err_string)?;
        Ok(jar.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Installation capturée : préparation (en tant qu'utilisateur), puis installation dans la copie
/// mise à l'écart (mot de passe demandé), puis paquet des fichiers nouveaux.
#[tauri::command]
async fn capture_run(
    workdir: String,
    build: String,
    install: String,
    name: String,
    version: String,
    install_needs: Option<bool>,
    needs: Option<Vec<tamga_core::builddeps::Need>>,
    python_requires: Option<Vec<String>>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Analysis, String> {
    use tauri::Emitter;
    *state.session.lock().unwrap() = None;
    let sys = system(&state);
    tamga_core::vlog!("interface", "installation capturée dans {workdir} : {build} / {install}");
    let install_needs = install_needs.unwrap_or(true);
    let pkg = tauri::async_runtime::spawn_blocking(move || -> Result<Package, String> {
        let wd = PathBuf::from(&workdir);
        let a1 = app.clone();
        let log = move |l: String| {
            let _ = a1.emit("install-log", l);
        };
        // Outils et bibliothèques qui manquent : installés d'abord (mot de passe administrateur).
        let needs = needs.unwrap_or_default();
        if install_needs && !needs.is_empty() {
            if let Some(m) = tamga_core::sysrepo::Manager::detect(&sys) {
                let a2 = app.clone();
                let _ = app.emit("install-log", format!("# {}", needs.iter().map(|n| n.label()).collect::<Vec<_>>().join(", ")));
                tamga_core::builddeps::install(&needs, m, tamga_core::install::Elevation::Pkexec, move |l| {
                    let _ = a2.emit("install-log", l);
                })
                .map_err(err_string)?;
            }
        }
        if !build.trim().is_empty() {
            let _ = app.emit("install-log", format!("$ {build}"));
            tamga_core::capture::build_with_deps(&wd, &build, install_needs, tamga_core::install::Elevation::Pkexec, &log).map_err(err_string)?;
        }
        let _ = app.emit("install-log", format!("# {install}"));
        let stage = tamga_core::capture::run_capture(&wd, &install, tamga_core::install::Elevation::Pkexec, &log).map_err(err_string)?;
        let pkg = tamga_core::capture::collect(&stage, &wd, &name, &version);
        tamga_core::capture::cleanup(&stage);
        let mut pkg = pkg.map_err(err_string)?;
        // Python : les modules demandés par le projet deviennent des dépendances du paquet.
        let reqs = python_requires.unwrap_or_default();
        if !reqs.is_empty() {
            pkg.meta.depends.extend(tamga_core::capture::python_depends(&reqs, &sys));
            pkg.meta.dep_family = sys.family;
        }
        Ok(pkg)
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(open_made(pkg, "captured", &state))
}

/// Windows : programmes installés (liste « Applications »).
#[tauri::command]
async fn win_installed_list() -> Result<Vec<tamga_core::winapps::WinApp>, String> {
    tauri::async_runtime::spawn_blocking(|| tamga_core::winapps::list().map_err(err_string))
        .await
        .map_err(|e| e.to_string())?
}

/// Plusieurs paquets d'un coup : cherche les paquets dans les fichiers, dossiers ou archives donnés.
#[tauri::command]
async fn multi_gather(paths: Vec<String>, state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let sys = system(&state);
    *state.multi.lock().unwrap() = None;
    tamga_core::vlog!("interface", "plusieurs paquets d'un coup : {}", paths.join(", "));
    let g = tauri::async_runtime::spawn_blocking(move || {
        let inputs: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        tamga_core::multi::gather(&inputs, &sys).map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())??;
    let view = serde_json::json!({ "items": g.items, "target": g.target, "skipped": g.skipped });
    *state.multi.lock().unwrap() = Some(Arc::new(g));
    Ok(view)
}

/// Installe d'un coup les paquets trouvés (convertis d'abord si besoin), avec un seul mot de passe.
#[tauri::command]
async fn multi_install(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<InstallResult, String> {
    use tauri::Emitter;
    let sys = system(&state);
    let g = state.multi.lock().unwrap().clone().ok_or_else(|| "err.multi_none".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let a1 = app.clone();
        let files = tamga_core::multi::prepare(&g, &sys, &move |k, d| {
            let _ = a1.emit("bundle-progress", serde_json::json!({ "key": k, "detail": d }));
        })
        .map_err(err_string)?;
        let target = g.target.ok_or_else(|| "err.install_not_here".to_string())?;
        let plan = tamga_core::install::plan_many(target, &files, &sys, tamga_core::install::Elevation::Pkexec).map_err(err_string)?;
        let _ = app.emit("install-log", format!("$ {}", plan.display));
        let a2 = app.clone();
        let code = tamga_core::install::run(&plan, move |l| {
            let _ = a2.emit("install-log", l);
        })
        .map_err(err_string)?;
        Ok(InstallResult { code, command: plan.display })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Résout les dépendances pour la cible choisie.
#[tauri::command]
async fn resolve_deps(
    format: Format,
    distro: TargetDistro,
    online: bool,
    bundle: Option<bool>,
    java_bundle: Option<bool>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<DepItem>, String> {
    use tauri::Emitter;
    let s = current(&state)?;
    let sys = system(&state);
    // Progression des recherches en ligne (bibliothèques manquantes) vers l'interface.
    let progress: tamga_core::repos::Progress = std::sync::Arc::new(move |key: &str, detail: &str| {
        let _ = app.emit("bundle-progress", serde_json::json!({ "key": key, "detail": detail }));
    });
    let bundle = bundle.unwrap_or(true);
    tamga_core::vlog!("interface", "recherche des dépendances : {format:?} pour {distro:?}, en ligne : {online}, bibliothèques fournies : {bundle}");
    let java_bundle = java_bundle.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || convert::resolve_deps(&s.pkg, &s.elf, format, distro, online, bundle, java_bundle, &sys, Some(progress)))
        .await
        .map_err(|e| e.to_string())
}

/// Formats que cette machine sait installer directement.
#[tauri::command]
fn installable_formats(state: State<'_, AppState>) -> Vec<Format> {
    tamga_core::install::installable_formats(&system(&state))
}

/// Résultat d'une installation.
#[derive(serde::Serialize)]
struct InstallResult {
    code: i32,
    command: String,
}

/// Installe un paquet converti avec le gestionnaire du système (mot de passe demandé par pkexec).
/// Chaque ligne affichée par l'installation est envoyée à l'interface (« install-log »).
#[tauri::command]
async fn install_package(path: String, format: Format, app: tauri::AppHandle, state: State<'_, AppState>) -> Result<InstallResult, String> {
    use tauri::Emitter;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let plan = tamga_core::install::plan(format, Path::new(&path), &sys, tamga_core::install::Elevation::Pkexec).map_err(err_string)?;
        let _ = app.emit("install-log", format!("$ {}", plan.display));
        let a2 = app.clone();
        let code = tamga_core::install::run(&plan, move |l| {
            let _ = a2.emit("install-log", l);
        })
        .map_err(err_string)?;
        Ok(InstallResult { code, command: plan.display })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// « L'installer sur cet ordinateur » : le paquet ouvert est installé en un clic. Déjà au format du
/// système : le fichier d'origine est installé tel quel. Sinon, TAMGA en fait d'abord un paquet pour cet
/// ordinateur (réglages par défaut, gardé dans Téléchargements). Étapes : « quick-step » ; lignes :
/// « install-log ».
#[tauri::command]
async fn quick_install(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    use tauri::Emitter;
    let s = current(&state)?;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || -> Result<serde_json::Value, String> {
        let Some(target) = tamga_core::multi::system_format(&sys) else { return Err("err.install_not_here".into()) };
        let real_file = s.source.is_file() && s.source.extension().map(|e| e != "installed").unwrap_or(true);
        let (file, converted) = if s.pkg.format == target && real_file {
            (s.source.clone(), false)
        } else {
            let _ = app.emit("quick-step", "quick.step_package");
            let opts = convert::here_options(target, tamga_core::installed::default_dir());
            let made = convert::convert(&s.pkg, &s.elf, &opts, &sys).map_err(err_string)?;
            (PathBuf::from(made.path), true)
        };
        let _ = app.emit("quick-step", "quick.step_install");
        let plan = tamga_core::install::plan(target, &file, &sys, tamga_core::install::Elevation::Pkexec).map_err(err_string)?;
        let _ = app.emit("install-log", format!("$ {}", plan.display));
        let a2 = app.clone();
        let code = tamga_core::install::run(&plan, move |l| {
            let _ = a2.emit("install-log", l);
        })
        .map_err(err_string)?;
        let mut programs: Vec<String> = s.pkg.tree.entries.keys().filter_map(|p| p.trim_start_matches('/').strip_prefix("usr/bin/").map(str::to_string)).filter(|p| !p.is_empty() && !p.contains('/')).collect();
        programs.sort();
        programs.dedup();
        // Entrées du menu : « Le lancer » après l'installation.
        let desktops: Vec<String> = s
            .pkg
            .tree
            .entries
            .keys()
            .map(|p| p.trim_start_matches('/'))
            .filter(|p| p.starts_with("usr/share/applications/") && p.ends_with(".desktop") && !p["usr/share/applications/".len()..].contains('/'))
            .map(|p| format!("/{p}"))
            .collect();
        Ok(serde_json::json!({ "code": code, "command": plan.display, "file": file, "converted": converted, "programs": programs, "desktops": desktops, "name": s.pkg.meta.name }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/* ---------------------------------------------------------------- graver et copier */

/// Dossier à mettre dans une image ISO : taille, nom du disque proposé, disque où il tient, fichier proposé.
#[tauri::command]
async fn disc_folder_info(path: String) -> Result<tamga_core::disc::FolderInfo, String> {
    tauri::async_runtime::spawn_blocking(move || tamga_core::disc::folder_info(Path::new(&path)).map_err(err_string))
        .await
        .map_err(|e| e.to_string())?
}

/// Outils de gravure qui manquent (Linux : xorriso).
#[tauri::command]
fn disc_tools(raw: Option<bool>) -> Vec<String> {
    tamga_core::disc::tools_missing_for(raw.unwrap_or(false)).into_iter().map(String::from).collect()
}

/// Installe les outils de gravure qui manquent (un mot de passe). Lignes : « install-log ».
#[tauri::command]
async fn disc_tools_install(raw: Option<bool>, app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    use tauri::Emitter;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let a2 = app.clone();
        tamga_core::disc::install_tools_for(&sys, tamga_core::install::Elevation::Pkexec, raw.unwrap_or(false), move |l| {
            let _ = a2.emit("install-log", l);
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Fait l'image ISO d'un dossier. Avancement : « disc-progress » (pourcentage).
#[tauri::command]
async fn disc_make_iso(dir: String, out: String, label: String, app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        let size = tamga_core::disc::make_iso(Path::new(&dir), Path::new(&out), &label, &|p| {
            let _ = app.emit("disc-progress", p);
        })
        .map_err(err_string)?;
        Ok(serde_json::json!({ "path": out, "size": size, "fits": tamga_core::disc::fits(size) }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Graveurs et lecteurs de cet ordinateur (rapide : on peut le demander souvent).
#[tauri::command]
async fn disc_drives() -> Vec<tamga_core::disc::Drive> {
    tauri::async_runtime::spawn_blocking(tamga_core::disc::drives).await.unwrap_or_default()
}

/// Le disque d'un graveur, lu précisément (place libre). Linux : seulement si xorriso est là.
#[tauri::command]
async fn disc_probe(id: String) -> Result<Option<tamga_core::disc::Media>, String> {
    tauri::async_runtime::spawn_blocking(move || tamga_core::disc::probe(&id).map_err(err_string))
        .await
        .map_err(|e| e.to_string())?
}

/// Fichiers et dossiers choisis : taille de chacun, total, nom du disque proposé.
#[tauri::command]
async fn disc_items(paths: Vec<String>) -> serde_json::Value {
    tauri::async_runtime::spawn_blocking(move || {
        let items: Vec<serde_json::Value> = paths
            .iter()
            .map(|p| {
                let path = std::path::PathBuf::from(p);
                let (bytes, files) = tamga_core::disc::items_size(std::slice::from_ref(&path));
                serde_json::json!({ "path": p, "name": path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.clone()), "dir": path.is_dir(), "bytes": bytes, "files": files })
            })
            .collect();
        let bytes: u64 = items.iter().filter_map(|i| i["bytes"].as_u64()).sum();
        let label = items.first().and_then(|i| i["name"].as_str()).map(tamga_core::disc::label_for).unwrap_or_default();
        serde_json::json!({ "items": items, "bytes": bytes, "label": label, "fits": tamga_core::disc::fits(bytes) })
    })
    .await
    .unwrap_or(serde_json::Value::Null)
}

/// Les vitesses que le graveur accepte avec le disque qui est dedans, et pourquoi la simulation n'est
/// pas possible (null : elle l'est).
#[tauri::command]
async fn disc_speeds(id: String) -> serde_json::Value {
    tauri::async_runtime::spawn_blocking(move || {
        let speeds = tamga_core::disc::speeds(&id).unwrap_or_default();
        let media = tamga_core::disc::probe(&id).ok().flatten();
        serde_json::json!({ "speeds": speeds, "sim": tamga_core::disc::simulate_problem(media.as_ref()), "family": media.map(|m| m.family) })
    })
    .await
    .unwrap_or(serde_json::Value::Null)
}

/// Grave des fichiers et des dossiers. Avancement : « disc-burn » ({ stage, pct } ; stage « live f b x » :
/// tampons et vitesse réelle).
#[tauri::command]
async fn disc_burn(id: String, paths: Vec<String>, label: String, way: tamga_core::disc::Way, close: bool, options: Option<tamga_core::disc::BurnOptions>, app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        let items: Vec<std::path::PathBuf> = paths.iter().map(std::path::PathBuf::from).collect();
        tamga_core::disc::with_options(options.unwrap_or_default(), || {
            tamga_core::disc::burn_data(&id, &items, &label, way, close, &|stage, pct| {
                let _ = app.emit("disc-burn", serde_json::json!({ "stage": stage, "pct": pct }));
            })
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Grave une image ISO telle quelle. Avancement : « disc-burn » ({ stage, pct }).
#[tauri::command]
async fn disc_burn_iso(id: String, iso: String, erase: bool, close: bool, password: Option<String>, options: Option<tamga_core::disc::BurnOptions>, app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::disc::with_options(options.unwrap_or_default(), || {
            tamga_core::disc::burn_image_with(&id, std::path::Path::new(&iso), password.as_deref(), erase, close, &|stage, pct| {
                let _ = app.emit("disc-burn", serde_json::json!({ "stage": stage, "pct": pct }));
            })
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// CD audio : morceaux choisis (un dossier donne ses morceaux) → durée, titre, artiste ; ceux qui ne
/// peuvent pas aller sur un CD, avec la raison.
#[tauri::command]
async fn audio_songs(paths: Vec<String>) -> serde_json::Value {
    tauri::async_runtime::spawn_blocking(move || {
        let list = tamga_core::audiocd::expand(&paths.iter().map(std::path::PathBuf::from).collect::<Vec<_>>());
        let mut songs = Vec::new();
        let mut bad = Vec::new();
        for p in list {
            match tamga_core::audiocd::song(&p) {
                Ok(s) => songs.push(serde_json::to_value(s).unwrap_or_default()),
                Err(e) => bad.push(serde_json::json!({ "path": p.to_string_lossy(), "error": err_string(e) })),
            }
        }
        serde_json::json!({ "songs": songs, "bad": bad })
    })
    .await
    .unwrap_or(serde_json::Value::Null)
}

/// Outils du CD audio qui manquent (ffmpeg ; Linux : cdrdao).
#[tauri::command]
fn audio_tools() -> Vec<String> {
    tamga_core::audiocd::tools_missing().into_iter().map(String::from).collect()
}

/// Installe les outils du CD audio (Linux : un mot de passe ; Windows : ffmpeg avec winget).
#[tauri::command]
async fn audio_tools_install(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    use tauri::Emitter;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let a2 = app.clone();
        tamga_core::audiocd::install_tools(&sys, tamga_core::install::Elevation::Pkexec, move |l| {
            let _ = a2.emit("install-log", l);
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Grave un CD audio. Avancement : « disc-burn » ({ stage, pct }) ; « prepare » : la conversion.
#[tauri::command]
async fn audio_burn(id: String, plan: tamga_core::audiocd::Plan, erase: bool, options: Option<tamga_core::disc::BurnOptions>, app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::disc::with_options(options.unwrap_or_default(), || {
            tamga_core::audiocd::burn(&id, &plan, erase, &|stage, pct| {
                let _ = app.emit("disc-burn", serde_json::json!({ "stage": stage, "pct": pct }));
            })
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// La musique convertie n'est plus utile (gravure finie) : place libérée.
#[tauri::command]
fn audio_forget() {
    tamga_core::audiocd::forget();
}

/// Pochettes : les parties dessinées par l'écran (JPEG en base64) mises dans un PDF à leur vraie taille.
#[tauri::command]
async fn cover_pdf(parts: Vec<(String, String)>, out: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let parts: Vec<tamga_core::cover::Part> = parts
            .iter()
            .map(|(kind, data)| Ok(tamga_core::cover::Part { kind: kind.clone(), jpeg: tamga_core::cover::from_base64(data)? }))
            .collect::<anyhow::Result<_>>()
            .map_err(err_string)?;
        tamga_core::cover::pdf(&parts, std::path::Path::new(&out)).map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Enregistre une partie refaite dans le format choisi (PNG, JPG, WebP, BMP, TIFF, PDF).
#[tauri::command]
async fn cover_save_part(kind: String, data: String, out: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || tamga_core::cover::save_part(&kind, &data, std::path::Path::new(&out)).map_err(err_string)).await.map_err(|e| e.to_string())?
}

/// Importe une pochette (image, ou première page d'un PDF).
#[tauri::command]
async fn cover_import(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || tamga_core::cover::import(std::path::Path::new(&path)).map_err(err_string)).await.map_err(|e| e.to_string())?
}

/// Installe l'outil qui lit les PDF (Linux).
#[tauri::command]
async fn cover_pdf_tool_install(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    use tauri::Emitter;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let a2 = app.clone();
        tamga_core::cover::install_pdf_tool(&sys, tamga_core::install::Elevation::Pkexec, move |l| {
            let _ = a2.emit("install-log", l);
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Une image de l'ordinateur pour la pochette (fond, photo).
#[tauri::command]
async fn cover_image(path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || tamga_core::cover::image_data_url(std::path::Path::new(&path)).map_err(err_string)).await.map_err(|e| e.to_string())?
}

/// Ouvre le PDF de la pochette avec le programme de l'ordinateur (pour l'imprimer).
#[tauri::command]
fn cover_open(path: String) -> Result<(), String> {
    if !path.to_lowercase().ends_with(".pdf") && !path.to_lowercase().ends_with(".png") {
        return Err("err.cover_image".into());
    }
    tauri_plugin_opener::open_path(&path, None::<&str>).map_err(|e| e.to_string())
}

/// DVD vidéo : vidéos choisies (un dossier donne ses vidéos) → durée, taille ; celles qui ne peuvent pas
/// aller sur un DVD, avec la raison.
#[tauri::command]
async fn dvd_videos(paths: Vec<String>) -> serde_json::Value {
    tauri::async_runtime::spawn_blocking(move || {
        let list = tamga_core::dvdvideo::expand(&paths.iter().map(std::path::PathBuf::from).collect::<Vec<_>>());
        let mut videos = Vec::new();
        let mut bad = Vec::new();
        for p in list {
            match tamga_core::dvdvideo::video(&p) {
                Ok(v) => videos.push(serde_json::to_value(v).unwrap_or_default()),
                Err(e) => bad.push(serde_json::json!({ "path": p.to_string_lossy(), "error": err_string(e) })),
            }
        }
        serde_json::json!({ "videos": videos, "bad": bad })
    })
    .await
    .unwrap_or(serde_json::Value::Null)
}

/// Taille d'image et qualité que TAMGA choisira (ou la raison : trop long…).
#[tauri::command]
fn dvd_estimate(seconds: Vec<f64>, dars: Vec<f64>, norm: tamga_core::dvdvideo::Norm, fill: bool, capacity: Option<u64>, audios: Option<usize>, subs: Option<usize>) -> Result<tamga_core::dvdvideo::Encoding, String> {
    tamga_core::dvdvideo::choose_with(&seconds, &dars, norm, fill, capacity.unwrap_or(tamga_core::dvdvideo::DVD5), audios.unwrap_or(1), subs.unwrap_or(0)).map_err(err_string)
}

/// Outils du DVD vidéo qui manquent (ffmpeg, dvdauthor, genisoimage).
#[tauri::command]
fn dvd_tools() -> Vec<String> {
    tamga_core::dvdvideo::tools_missing().into_iter().map(String::from).collect()
}

/// Installe les outils du DVD vidéo (Linux : un mot de passe).
#[tauri::command]
async fn dvd_tools_install(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    use tauri::Emitter;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let a2 = app.clone();
        tamga_core::dvdvideo::install_tools(&sys, tamga_core::install::Elevation::Pkexec, move |l| {
            let _ = a2.emit("install-log", l);
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Grave le DVD vidéo. Avancement : « disc-burn » (convert, author, image, puis la gravure).
#[tauri::command]
async fn dvd_burn(id: String, plan: tamga_core::dvdvideo::Plan, erase: bool, options: Option<tamga_core::disc::BurnOptions>, app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::disc::with_options(options.unwrap_or_default(), || {
            tamga_core::dvdvideo::burn(&id, &plan, erase, &|stage, pct| {
                let _ = app.emit("disc-burn", serde_json::json!({ "stage": stage, "pct": pct }));
            })
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Enregistre seulement l'image du DVD vidéo (.iso).
#[tauri::command]
async fn dvd_iso(plan: tamga_core::dvdvideo::Plan, out: String, capacity: Option<u64>, app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::dvdvideo::save_iso(&plan, capacity.unwrap_or(tamga_core::dvdvideo::DVD5), std::path::Path::new(&out), &|stage, pct| {
            let _ = app.emit("disc-burn", serde_json::json!({ "stage": stage, "pct": pct }));
        })
        .map(|_| ())
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// VCD, SVCD, CVD : taille d'image et qualité que TAMGA choisira (ou la raison : trop long…).
#[tauri::command]
fn vcd_estimate(kind: tamga_core::vcd::Kind, seconds: Vec<f64>, norm: tamga_core::dvdvideo::Norm, fill: bool, sectors: Option<u64>) -> Result<tamga_core::dvdvideo::Encoding, String> {
    tamga_core::vcd::choose(kind, &seconds, norm, fill, sectors.unwrap_or(tamga_core::vcd::CD80)).map_err(err_string)
}

/// Outils du CD vidéo qui manquent (ffmpeg, vcdimager, cdrdao).
#[tauri::command]
fn vcd_tools() -> Vec<String> {
    tamga_core::vcd::tools_missing().into_iter().map(String::from).collect()
}

/// Installe les outils du CD vidéo (Linux : un mot de passe).
#[tauri::command]
async fn vcd_tools_install(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    use tauri::Emitter;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let a2 = app.clone();
        tamga_core::vcd::install_tools(&sys, tamga_core::install::Elevation::Pkexec, move |l| {
            let _ = a2.emit("install-log", l);
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Grave le VCD, SVCD ou CVD. Avancement : « disc-burn » (convert, image, puis la gravure).
#[tauri::command]
async fn vcd_burn(id: String, plan: tamga_core::vcd::Plan, erase: bool, options: Option<tamga_core::disc::BurnOptions>, app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::disc::with_options(options.unwrap_or_default(), || {
            tamga_core::vcd::burn(&id, &plan, erase, &|stage, pct| {
                let _ = app.emit("disc-burn", serde_json::json!({ "stage": stage, "pct": pct }));
            })
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Enregistre seulement l'image du CD vidéo (.cue et .bin).
#[tauri::command]
async fn vcd_image(plan: tamga_core::vcd::Plan, out: String, sectors: Option<u64>, app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        let mut cue = std::path::PathBuf::from(&out);
        cue.set_extension("cue");
        tamga_core::vcd::make_image(&plan, sectors.unwrap_or(tamga_core::vcd::CD80), &cue, &|stage, pct| {
            let _ = app.emit("disc-burn", serde_json::json!({ "stage": stage, "pct": pct }));
        })
        .map(|_| ())
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn vcd_forget() {
    tamga_core::vcd::forget();
}

/// Fichiers vidéo (DivX, MKV, MP4) : taille d'image et qualité que TAMGA choisira (ou la raison).
#[tauri::command]
fn vfile_estimate(kind: tamga_core::videofile::Kind, videos: Vec<tamga_core::dvdvideo::Video>, fill: bool, capacity: Option<u64>) -> Result<tamga_core::videofile::Encoding, String> {
    tamga_core::videofile::choose(kind, &videos, fill, capacity.unwrap_or(tamga_core::videofile::DVD5)).map_err(err_string)
}

/// Ce qui manque : « ffmpeg », « rpmfusion », « packman » (ffmpeg complet d'un autre dépôt), « codecs »,
/// et l'outil de gravure.
#[tauri::command]
fn vfile_tools(kind: tamga_core::videofile::Kind, burn: Option<bool>) -> Vec<String> {
    tamga_core::videofile::tools_missing(kind, burn.unwrap_or(true))
}

#[tauri::command]
async fn vfile_tools_install(kind: tamga_core::videofile::Kind, burn: Option<bool>, app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    use tauri::Emitter;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let a2 = app.clone();
        tamga_core::videofile::install_tools(kind, burn.unwrap_or(true), &sys, tamga_core::install::Elevation::Pkexec, move |l| {
            let _ = a2.emit("install-log", l);
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// ffmpeg est-il là (pour lire les vidéos) ?
#[tauri::command]
fn video_has_ffmpeg() -> bool {
    tamga_core::audiocd::tool("ffmpeg").is_some() && tamga_core::audiocd::tool("ffprobe").is_some()
}

#[tauri::command]
async fn video_ffmpeg_install(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    use tauri::Emitter;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let a2 = app.clone();
        tamga_core::videofile::install_ffmpeg(&sys, tamga_core::install::Elevation::Pkexec, move |l| {
            let _ = a2.emit("install-log", l);
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Grave les vidéos converties en disque de données. Avancement : « disc-burn » (convert, puis la gravure).
#[tauri::command]
async fn vfile_burn(id: String, plan: tamga_core::videofile::Plan, erase: bool, options: Option<tamga_core::disc::BurnOptions>, app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::disc::with_options(options.unwrap_or_default(), || {
            tamga_core::videofile::burn(&id, &plan, erase, &|stage, pct| {
                let _ = app.emit("disc-burn", serde_json::json!({ "stage": stage, "pct": pct }));
            })
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Enregistre seulement les vidéos converties dans un dossier (clé USB, télé…).
#[tauri::command]
async fn vfile_save(plan: tamga_core::videofile::Plan, dir: String, capacity: Option<u64>, app: tauri::AppHandle) -> Result<usize, String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::videofile::save(&plan, capacity.unwrap_or(tamga_core::videofile::DVD5), std::path::Path::new(&dir), &|stage, pct| {
            let _ = app.emit("disc-burn", serde_json::json!({ "stage": stage, "pct": pct }));
        })
        .map(|(_, files)| files.len())
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn vfile_forget() {
    tamga_core::videofile::forget();
}

/// Une petite image d'une vidéo (bouton du menu du DVD).
#[tauri::command]
async fn dvd_thumb(path: String, at: f64, width: Option<u32>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || tamga_core::dvdvideo::thumbnail(std::path::Path::new(&path), at, width.unwrap_or(256)).map_err(err_string)).await.map_err(|e| e.to_string())?
}

/// L'image du DVD n'est plus utile (gravure finie) : place libérée.
#[tauri::command]
fn dvd_forget() {
    tamga_core::dvdvideo::forget();
}

/// Les clés et disques USB (jamais le disque du système).
#[tauri::command]
async fn usb_sticks() -> Vec<tamga_core::usb::Stick> {
    tauri::async_runtime::spawn_blocking(tamga_core::usb::sticks).await.unwrap_or_default()
}

/// Ce qu'est une image pour une clé USB (démarre-t-elle si on la copie ?).
#[tauri::command]
async fn usb_image_info(path: String) -> Result<tamga_core::usb::Image, String> {
    tauri::async_runtime::spawn_blocking(move || tamga_core::usb::image_info(std::path::Path::new(&path)).map_err(err_string)).await.map_err(|e| e.to_string())?
}

/// Linux : les outils qui manquent pour mettre cette image sur une clé (clé d'installation de Windows).
#[tauri::command]
async fn usb_tools(path: String) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::usb::image_info(std::path::Path::new(&path)).map(|i| tamga_core::usb::tools_missing(&i).iter().map(|t| t.to_string()).collect()).unwrap_or_default()
    })
    .await
    .unwrap_or_default()
}

/// Installe ces outils (mot de passe d'administrateur).
#[tauri::command]
async fn usb_tools_install(path: String, app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    use tauri::Emitter;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let img = tamga_core::usb::image_info(std::path::Path::new(&path)).map_err(err_string)?;
        let a2 = app.clone();
        tamga_core::usb::install_tools(&img, &sys, tamga_core::install::Elevation::Pkexec, move |l| {
            let _ = a2.emit("install-log", l);
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Met l'image sur la clé (mot de passe d'administrateur), puis la relit pour comparer.
#[tauri::command]
async fn usb_write(id: String, path: String, app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::usb::write(&id, std::path::Path::new(&path), tamga_core::install::Elevation::Pkexec, &|stage, pct| {
            let _ = app.emit("usb-write", serde_json::json!({ "stage": stage, "pct": pct }));
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ce que contient une image de disque (.iso, .cue, .nrg, .ccd, .toc…), et où irait sa conversion.
#[tauri::command]
async fn disc_image_info(path: String, password: Option<String>) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = std::path::Path::new(&path);
        let info = tamga_core::disc::image_info_with(p, password.as_deref()).map_err(err_string)?;
        let out = if info.format == "iso" {
            String::new()
        } else {
            tamga_core::discimg::read_with(p, password.as_deref()).map(|l| tamga_core::discimg::default_out(p, &l).to_string_lossy().into_owned()).unwrap_or_default()
        };
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut v = serde_json::to_value(&info).map_err(|e| e.to_string())?;
        v["path"] = serde_json::json!(path);
        v["name"] = serde_json::json!(name);
        v["out"] = serde_json::json!(out);
        Ok(v)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Convertit une image en .iso, ou en .bin + .cue s'il y a de la musique. Avancement : « disc-progress ».
#[tauri::command]
async fn disc_convert(path: String, out: String, password: Option<String>, app: tauri::AppHandle) -> Result<tamga_core::discimg::Converted, String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        let layout = tamga_core::discimg::read_with(std::path::Path::new(&path), password.as_deref()).map_err(err_string)?;
        tamga_core::discimg::convert(&layout, std::path::Path::new(&out), &|p| {
            let _ = app.emit("disc-progress", p);
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Efface un disque réinscriptible (rapide ou complet). Avancement : « disc-burn » ({ stage, pct }).
#[tauri::command]
async fn disc_erase(id: String, full: bool, app: tauri::AppHandle) -> Result<(), String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::disc::erase(&id, full, &|stage, pct| {
            let _ = app.emit("disc-burn", serde_json::json!({ "stage": stage, "pct": pct }));
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Disque d'un lecteur à copier : nom, taille, image proposée.
#[tauri::command]
async fn disc_copy_info(id: String) -> Result<tamga_core::disc::CopyInfo, String> {
    tauri::async_runtime::spawn_blocking(move || tamga_core::disc::copy_info(&id).map_err(err_string))
        .await
        .map_err(|e| e.to_string())?
}

/// Copie un disque dans une image ISO. Avancement : « disc-progress » (pourcentage).
#[tauri::command]
async fn disc_copy(id: String, out: String, app: tauri::AppHandle) -> Result<serde_json::Value, String> {
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        let size = tamga_core::disc::copy_to_iso(&id, std::path::Path::new(&out), &|p| {
            let _ = app.emit("disc-progress", p);
        })
        .map_err(err_string)?;
        Ok(serde_json::json!({ "path": out, "size": size }))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// « Le lancer » : programme qui vient d'être installé, lancé depuis son entrée du menu (seulement une
/// entrée du menu du système).
#[tauri::command]
fn launch_installed(desktop: String) -> Result<(), String> {
    let in_menu = ["/usr/share/applications/", "/usr/local/share/applications/"].iter().any(|d| desktop.starts_with(d) && !desktop[d.len()..].contains('/'));
    if !in_menu || !desktop.ends_with(".desktop") {
        return Err("err.launch_none".into());
    }
    tamga_core::launch::desktop(Path::new(&desktop)).map_err(err_string)
}

/// Chemin de sortie conseillé : même dossier que le paquet d'origine.
#[tauri::command]
fn default_output(format: Format, mut meta: MetaOverride, compression: Option<String>, java_bundle: Option<bool>, state: State<'_, AppState>) -> Result<String, String> {
    let s = current(&state)?;
    // Champs vides : on garde ceux du paquet (le nom proposé ne doit pas commencer par « _ »).
    meta.name = meta.name.filter(|n| !n.trim().is_empty());
    meta.version = meta.version.filter(|v| !v.trim().is_empty());
    // Architecture choisie (ex. aarch64 → …_arm64.deb) et Java inclus : comme le paquet créé.
    let name = convert::suggested_file_name(&s.pkg, &s.elf, &meta, format, compression.as_deref(), java_bundle.unwrap_or(false), &system(&state));
    let dir = s.source.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
    Ok(dir.join(name).to_string_lossy().to_string())
}

/// Lance la conversion.
#[tauri::command]
async fn convert_package(options: ConvertOptions, state: State<'_, AppState>) -> Result<ConvertResult, String> {
    let s = current(&state)?;
    let sys = system(&state);
    tamga_core::vlog!(
        "interface",
        "conversion demandée → {}{}",
        options.output.display(),
        options.bundled.as_ref().map(|b| format!(", {} bibliothèque(s) fournie(s)", b.len())).unwrap_or_default()
    );
    tauri::async_runtime::spawn_blocking(move || convert::convert(&s.pkg, &s.elf, &options, &sys).map_err(err_string))
        .await
        .map_err(|e| e.to_string())?
}

/// Vide le cache local des recherches en ligne.
#[tauri::command]
fn clear_cache() -> Result<(), String> {
    deps::clear_cache().map_err(|e| e.to_string())
}

/// Ferme l'application.
#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .setup(|app| {
            // Ménage d'une mise à jour précédente (anciens fichiers mis de côté, téléchargements).
            std::thread::spawn(tamga_core::update::cleanup);
            // Test automatique de bout en bout (versions de développement seulement).
            #[cfg(debug_assertions)]
            if let Ok(script) = std::env::var("TAMGA_E2E_JS") {
                use tauri::Manager;
                if let Some(w) = app.get_webview_window("main") {
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_secs(3));
                        let _ = w.eval(&script);
                    });
                }
            }
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            port_name,
            port_start,
            port_finish,
            port_build,
            win_available,
            installed_list,
            analyze_installed,
            multi_gather,
            multi_install,
            folder_inspect,
            win_installed_list,
            folder_package,
            capture_guess,
            capture_run,
            source_open,
            appimages_list,
            appimages_check,
            appimage_update,
            appimage_restore,
            appimage_remove_old,
            appimage_launch,
            appimage_set_source,
            appimages_settings,
            source_install,
            capture_build_artifact,
            settings_read,
            settings_write,
            settings_location,
            update_info,
            update_check,
            update_install,
            update_restart,
            win_program_info,
            build_win_program,
            extract_java,
            jar_info,
            icon_preview,
            build_installers,
            check_package,
            convert_file,
            set_verbose,
            list_terminals,
            open_terminal,
            journal_read,
            system_info,
            analyze,
            resolve_deps,
            default_output,
            convert_package,
            installable_formats,
            install_package,
            quick_install,
            launch_installed,
            disc_folder_info,
            disc_tools,
            disc_tools_install,
            disc_make_iso,
            disc_drives,
            disc_probe,
            disc_items,
            disc_burn,
            disc_burn_iso,
            disc_speeds,
            audio_songs,
            audio_tools,
            audio_tools_install,
            audio_burn,
            audio_forget,
            cover_pdf,
            cover_save_part,
            cover_import,
            cover_pdf_tool_install,
            cover_image,
            cover_open,
            dvd_videos,
            dvd_estimate,
            dvd_tools,
            dvd_tools_install,
            dvd_burn,
            dvd_iso,
            dvd_forget,
            dvd_thumb,
            vcd_estimate,
            vcd_tools,
            vcd_tools_install,
            vcd_burn,
            vcd_image,
            vcd_forget,
            vfile_estimate,
            vfile_tools,
            vfile_tools_install,
            video_has_ffmpeg,
            video_ffmpeg_install,
            vfile_burn,
            vfile_save,
            vfile_forget,
            disc_erase,
            disc_copy_info,
            disc_image_info,
            disc_convert,
            disc_copy,
            usb_sticks,
            usb_image_info,
            usb_tools,
            usb_tools_install,
            usb_write,
            clear_cache,
            follow_list,
            follow_add,
            follow_probe,
            follow_package_source,
            follow_check,
            follow_install,
            follow_remove,
            follow_system,
            follow_take_back,
            follow_set_auto,
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}

/// Vérifie un paquet créé (TAMGA, puis lintian / rpmlint / namcap s'ils sont installés).
#[tauri::command]
async fn check_package(path: String, format: Format, state: State<'_, AppState>) -> Result<tamga_core::check::CheckReport, String> {
    let sys = system(&state);
    tamga_core::vlog!("interface", "vérification demandée : {path}");
    tauri::async_runtime::spawn_blocking(move || tamga_core::check::check(Path::new(&path), format, &sys)).await.map_err(|e| e.to_string())
}

/// Résultat d'un paquet dans une conversion de plusieurs paquets.
#[derive(serde::Serialize)]
struct BatchItem {
    name: String,
    result: Option<ConvertResult>,
    error: Option<String>,
    /// Certaines dépendances restent introuvables.
    missing: bool,
}

/// Convertit un paquet de la liste, sans toucher au paquet ouvert dans l'interface.
#[tauri::command]
async fn convert_file(
    path: String,
    options: ConvertOptions,
    bump: bool,
    allow_installer: Option<bool>,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<BatchItem, String> {
    use tauri::Emitter;
    let sys = system(&state);
    tamga_core::vlog!("interface", "conversion par lot : {path} → {:?}", options.format);
    let progress: tamga_core::repos::Progress = std::sync::Arc::new(move |key: &str, detail: &str| {
        let _ = app.emit("bundle-progress", serde_json::json!({ "key": key, "detail": detail }));
    });
    let allow = allow_installer.unwrap_or(false);
    let p = PathBuf::from(&path);
    tauri::async_runtime::spawn_blocking(move || {
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let run = || -> anyhow::Result<ConvertResult> {
            let lo = convert::LoadOptions { allow_installer: allow, progress: Some(progress.clone()), ..Default::default() };
            let pkg = convert::load_with(&p, &lo)?;
            if pkg.format == options.format && !p.is_dir() && pkg.meta.java.is_none() && !pkg.warnings.iter().any(|w| w == "warn.install4j_ran") {
                anyhow::bail!("err.same_format");
            }
            let (_, elf) = convert::analyze(&pkg, &p);
            let mut o = options.clone();
            o.deps = None;
            o.bundled = None;
            o.meta = Default::default();
            if bump {
                o.meta.release = Some(tamga_core::version::bump_release(&pkg.meta.release));
            }
            // Java inclus seulement pour les programmes Java.
            o.java_bundle = options.java_bundle && pkg.meta.java.is_some();
            o.online = options.online || o.java_bundle;
            convert::convert_with_progress(&pkg, &elf, &o, &sys, Some(progress))
        };
        match run() {
            Ok(r) => {
                let missing = r.warnings.iter().any(|w| w == "warn.missing_deps");
                Ok(BatchItem { name, result: Some(r), error: None, missing })
            }
            Err(e) => Ok(BatchItem { name, result: None, error: Some(err_string(e)), missing: false }),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Récupère le programme Java du paquet ouvert en un seul .jar (dans `out_dir`).
#[tauri::command]
async fn extract_java(out_dir: String, state: State<'_, AppState>) -> Result<tamga_core::jarout::Extracted, String> {
    let s = current(&state)?;
    tamga_core::vlog!("interface", "récupération du programme Java de {} dans {out_dir}", s.source.display());
    tauri::async_runtime::spawn_blocking(move || {
        let app = tamga_core::jarout::find(&s.pkg).ok_or_else(|| "err.no_java_program".to_string())?;
        tamga_core::jarout::extract(&s.pkg, &app, Path::new(&out_dir)).map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Programme Windows (.exe ou dossier) : nom, version, éditeur, icône, programmes trouvés.
#[tauri::command]
async fn win_program_info(path: String, main_exe: Option<String>) -> Result<tamga_core::winprog::WinProgram, String> {
    tauri::async_runtime::spawn_blocking(move || tamga_core::winprog::inspect(Path::new(&path), main_exe.as_deref()).map_err(err_string))
        .await
        .map_err(|e| e.to_string())?
}

/// Installateur Windows et version portable d'un programme Windows (événements « wizard-item »).
#[tauri::command]
async fn build_win_program(
    app: tauri::AppHandle,
    path: String,
    main_exe: Option<String>,
    choices: tamga_core::java::JarChoices,
    targets: Vec<String>,
    out_dir: String,
) -> Result<Vec<tamga_core::java::WizardItem>, String> {
    use tauri::Emitter;
    tamga_core::vlog!("interface", "programme Windows {path} → {targets:?} dans {out_dir}");
    let a1 = app.clone();
    let progress: tamga_core::repos::Progress = Arc::new(move |key: &str, detail: &str| {
        let _ = a1.emit("bundle-progress", serde_json::json!({ "key": key, "detail": detail }));
    });
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::winprog::build_all(Path::new(&path), main_exe.as_deref(), &choices, &targets, Path::new(&out_dir), progress, |item| {
            let _ = app.emit("wizard-item", item);
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Cette version de TAMGA sait-elle fabriquer des installateurs Windows ?
#[tauri::command]
fn win_available() -> bool {
    tamga_core::winpack::available()
}

/// Informations d'un programme Java (.jar) pour l'assistant « Créer un installateur ».
#[tauri::command]
async fn jar_info(path: String) -> Result<tamga_core::java::JarDetails, String> {
    tamga_core::vlog!("interface", "assistant : lecture de {path}");
    tauri::async_runtime::spawn_blocking(move || tamga_core::java::details(Path::new(&path)).map_err(err_string))
        .await
        .map_err(|e| e.to_string())?
}

/// Aperçu d'une image choisie comme icône (ou de l'icône créée par TAMGA si `path` est vide).
#[tauri::command]
fn icon_preview(path: Option<String>, title: String) -> Result<String, String> {
    let img = match path.filter(|p| !p.is_empty()) {
        Some(p) => {
            let data = std::fs::read(&p).map_err(|e| e.to_string())?;
            tamga_core::icons::load(&data).map_err(err_string)?
        }
        None => tamga_core::icons::generated(&title),
    };
    Ok(tamga_core::icons::data_url(&img))
}

/// Assistant : fabrique les installateurs demandés à partir du .jar.
#[tauri::command]
async fn build_installers(
    path: String,
    choices: tamga_core::java::JarChoices,
    java_bundle: bool,
    targets: Vec<String>,
    out_dir: String,
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<Vec<tamga_core::java::WizardItem>, String> {
    use tauri::Emitter;
    let sys = system(&state);
    tamga_core::vlog!("interface", "assistant : {path} → {} (Java inclus : {java_bundle}) dans {out_dir}", targets.join(", "));
    let a1 = app.clone();
    let progress: tamga_core::repos::Progress = Arc::new(move |key: &str, detail: &str| {
        let _ = a1.emit("bundle-progress", serde_json::json!({ "key": key, "detail": detail }));
    });
    tauri::async_runtime::spawn_blocking(move || {
        tamga_core::java::build_installers(Path::new(&path), &choices, java_bundle, &targets, Path::new(&out_dir), &sys, progress, |item| {
            let _ = app.emit("wizard-item", item);
        })
        .map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Réglages du mode verbeux, envoyés par l'interface.
#[derive(serde::Serialize)]
struct VerboseState {
    enabled: bool,
    journal: String,
}

/// Active ou désactive le mode verbeux (journal dans ~/.cache/tamga/journal.log).
#[tauri::command]
fn set_verbose(enabled: bool, state: State<'_, AppState>) -> Result<VerboseState, String> {
    let journal = tamga_core::journal::path().to_string_lossy().to_string();
    if enabled {
        tamga_core::journal::enable(true, false).map_err(|e| e.to_string())?;
        let sys = system(&state);
        tamga_core::vlog!(
            "système",
            "{} {} — famille {:?}, {}, glibc {}, outils : {}",
            sys.name,
            sys.version_id,
            sys.family,
            sys.arch,
            sys.glibc.clone().unwrap_or_default(),
            sys.tools.join(", ")
        );
    } else {
        tamga_core::journal::disable();
    }
    Ok(VerboseState { enabled, journal })
}

/// Terminaux installés, et celui choisi automatiquement.
#[derive(serde::Serialize)]
struct Terminals {
    auto: Option<tamga_core::terminal::TerminalInfo>,
    available: Vec<tamga_core::terminal::TerminalInfo>,
    /// Liste complète des terminaux connus (ceux qui ne sont pas installés sont grisés).
    all: Vec<tamga_core::terminal::TerminalChoice>,
}

#[tauri::command]
async fn list_terminals() -> Terminals {
    Terminals { auto: tamga_core::terminal::auto(), available: tamga_core::terminal::available(), all: tamga_core::terminal::all() }
}

/// Ouvre un terminal qui affiche le journal en direct. Retourne le nom du terminal.
#[tauri::command]
fn open_terminal(terminal: String, custom: Option<String>) -> Result<tamga_core::terminal::Opened, String> {
    let journal = tamga_core::journal::path();
    if let Some(d) = journal.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if !journal.exists() {
        let _ = std::fs::write(&journal, b"");
    }
    tamga_core::terminal::open(&terminal, custom.as_deref(), &journal.to_string_lossy()).map_err(err_string)
}

/// Journal affiché dans TAMGA (sans terminal) : les lignes écrites depuis `from`.
#[tauri::command]
fn journal_read(from: Option<u64>) -> tamga_core::journal::Chunk {
    tamga_core::journal::read_from(&tamga_core::journal::path(), from)
}

/// Mode texte : `tamga convert paquet.deb --to rpm` (sans fenêtre).
pub fn run_cli_if_requested() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first()?;
    if tamga_core::cli::is_cli_command(first) {
        Some(tamga_core::cli::run(&args))
    } else {
        None
    }
}

// ---------------------------------------------------------------- mise à jour de TAMGA

/// Version installée : numéro de construction, façon d'être installé.
#[tauri::command]
fn update_info() -> tamga_core::update::Installed {
    tamga_core::update::detect()
}

/// Cherche une nouvelle version sur GitHub.
#[tauri::command]
async fn update_check(state: State<'_, AppState>) -> Result<tamga_core::update::Check, String> {
    let c = tauri::async_runtime::spawn_blocking(tamga_core::update::check).await.map_err(|e| e.to_string())?.map_err(err_string)?;
    *state.update.lock().unwrap() = Some(c.clone());
    Ok(c)
}

/// Télécharge et installe la nouvelle version trouvée (événements « update-progress »).
#[tauri::command]
async fn update_install(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    use tauri::Emitter;
    let c = state.update.lock().unwrap().clone().ok_or_else(|| "err.update_no_asset".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let a1 = app.clone();
        let mut last = (u64::MAX, 0u64);
        let mut progress = move |done: u64, total: u64| {
            // Pas plus d'un événement par pour cent.
            let pct = if total > 0 { done * 100 / total } else { done / (1024 * 1024) };
            if pct != last.0 || done == total {
                last = (pct, done);
                let _ = a1.emit("update-progress", serde_json::json!({ "stage": "download", "done": done, "total": total }));
            }
        };
        let file = tamga_core::update::download(&c, &mut progress).map_err(err_string)?;
        let _ = app.emit("update-progress", serde_json::json!({ "stage": "install" }));
        tamga_core::update::install(&c, &file, tamga_core::install::Elevation::Pkexec, |l| tamga_core::vlog!("mise à jour", "{l}")).map_err(err_string)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Relance TAMGA (la nouvelle version) et ferme celui-ci.
#[tauri::command]
fn update_restart(app: tauri::AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    let cur = state.update.lock().unwrap().as_ref().map(|c| c.current.clone()).unwrap_or_else(tamga_core::update::detect);
    tamga_core::update::relaunch(&cur).map_err(err_string)?;
    app.exit(0);
    Ok(())
}

// ---------------------------------------------------------------- paramètres (fichier settings.json)

/// Paramètres de l'interface, lus dans leur fichier.
#[tauri::command]
fn settings_read() -> serde_json::Map<String, serde_json::Value> {
    tamga_core::prefs::read()
}

/// Enregistre les paramètres de l'interface (commande synchrone : les écritures restent dans l'ordre).
#[tauri::command]
fn settings_write(values: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    tamga_core::prefs::write(&values).map_err(|e| format!("{e:#}"))
}

/// Emplacement du fichier des paramètres (affiché dans les Paramètres).
#[tauri::command]
fn settings_location() -> String {
    tamga_core::prefs::path().to_string_lossy().to_string()
}


/* ------------------------------------------------------------------ suivre un logiciel */

/// Logiciels suivis, et si la vérification en arrière-plan est en place.
#[derive(serde::Serialize)]
struct FollowView {
    follows: tamga_core::follow::Follows,
    scheduled: bool,
    /// Logiciels dont une nouvelle version attend.
    updates: Vec<String>,
    /// Logiciels confiés au gestionnaire de mises à jour du système, et ce qu'il est possible d'y confier.
    system: tamga_core::sysrepo::Status,
}

fn follow_view() -> FollowView {
    let follows = tamga_core::follow::load();
    // Les logiciels confiés au système sont mis à jour par lui.
    let updates = follows.items.iter().filter(|f| f.system.is_none() && f.update_available()).map(|f| f.id.clone()).collect();
    let system = tamga_core::sysrepo::status(&tamga_core::distro::SystemInfo::detect());
    FollowView { follows, scheduled: tamga_core::follow::scheduled(), updates, system }
}

#[tauri::command]
fn follow_list() -> FollowView {
    follow_view()
}

/// Résultat de l'ajout : le logiciel suivi et les clés de l'éditeur importées (à comparer avec son site).
#[derive(serde::Serialize)]
struct FollowAdded {
    item: tamga_core::follow::Followed,
    keys: Vec<tamga_core::signature::KeyInfo>,
}

/// Suivre un logiciel : `input` est une ligne « deb … », un fichier .repo (contenu ou adresse), un projet
/// GitHub, un fichier latest-linux.yml ou un lien ; `key` : fichier ou adresse de la clé de l'éditeur ;
/// `installed` : version déjà installée (logiciel qu'on vient de convertir).
#[tauri::command]
async fn follow_add(input: String, package: Option<String>, key: Option<String>, name: Option<String>, installed: Option<String>, code: Option<bool>, state: State<'_, AppState>) -> Result<FollowAdded, String> {
    use tamga_core::follow;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || -> anyhow::Result<FollowAdded> {
        let net = follow::Net::new();
        let mut st = follow::load();
        // « code » : suivre le code source du projet (fabriqué à chaque nouvelle version).
        let d = if code.unwrap_or(false) { follow::detect_code(&input)? } else { follow::detect_source(&input, package.as_deref(), &net)? };
        if d.needs_package {
            anyhow::bail!("err.follow_need_package");
        }
        let id = follow::make_id(name.as_deref().filter(|n| !n.trim().is_empty()).unwrap_or(&d.id));
        if st.items.iter().any(|f| f.id == id) {
            anyhow::bail!("err.follow_exists: {id}");
        }
        let mut f = follow::Followed { id: id.clone(), source: d.source, key: false, installed: installed.filter(|v| !v.is_empty()), installed_mark: None, latest: None, checked: None, error: None, system: None };
        let mut keys = Vec::new();
        if let Some(k) = key.as_deref().map(str::trim).filter(|k| !k.is_empty()).or(d.key_url.as_deref()) {
            let bytes = if k.starts_with("https://") {
                net.get(k)?
            } else if k.starts_with("http://") {
                anyhow::bail!("err.follow_not_https")
            } else {
                std::fs::read(k)?
            };
            keys = follow::store_key(&id, &bytes)?;
            f.key = true;
        }
        let r = follow::latest(&net, &f, &sys);
        if let Err(e) = r {
            // La clé importée ne sert plus si le logiciel n'est pas suivi.
            let _ = std::fs::remove_file(follow::dir().join("cles").join(format!("{id}.key")));
            return Err(e);
        }
        f.latest = r.ok();
        f.checked = Some(follow::now());
        st.items.push(f.clone());
        follow::save(&st)?;
        if !follow::scheduled() {
            let _ = follow::schedule(true);
        }
        Ok(FollowAdded { item: f, keys })
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(err_string)
}

/// Écran simple « Suivre un logiciel » : TAMGA regarde l'adresse donnée (type de source, paquets du
/// dépôt, paquet proposé, clé de l'éditeur trouvée et vérifiée), sans rien enregistrer.
#[tauri::command]
async fn follow_probe(input: String, package: Option<String>, state: State<'_, AppState>) -> Result<tamga_core::follow::Probe, String> {
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let net = tamga_core::follow::Net::new();
        tamga_core::follow::probe(&input, package.as_deref(), &net, &sys)
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(err_string)
}

/// Le paquet ouvert dit-il où il cherche ses mises à jour (programme Electron) ? Retourne ce qu'il
/// faut donner à follow_add, le nom proposé et la version du paquet.
#[tauri::command]
fn follow_package_source(state: State<'_, AppState>) -> Option<serde_json::Value> {
    let s = current(&state).ok()?;
    let src = tamga_core::follow::source_from_package(&s.pkg.tree)?;
    let input = match &src {
        tamga_core::follow::Source::Feed { url } => url.clone(),
        tamga_core::follow::Source::Github { repo } => format!("https://github.com/{repo}"),
        _ => return None,
    };
    Some(serde_json::json!({ "input": input, "id": tamga_core::follow::make_id(&s.pkg.meta.name), "version": s.pkg.meta.version }))
}

/// Cherche les nouvelles versions de tous les logiciels suivis.
#[tauri::command]
async fn follow_check(state: State<'_, AppState>) -> Result<FollowView, String> {
    use tamga_core::follow;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let net = follow::Net::new();
        let mut st = follow::load();
        for f in st.items.iter_mut().filter(|f| f.system.is_none()) {
            follow::check(&net, f, &sys);
        }
        follow::save(&st).map_err(err_string)?;
        Ok(follow_view())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Installe (ou met à jour) un logiciel suivi. Étapes envoyées à l'interface (« follow-step »),
/// lignes de l'installation aussi (« install-log »).
#[tauri::command]
async fn follow_install(id: String, app: tauri::AppHandle, state: State<'_, AppState>) -> Result<FollowView, String> {
    use tamga_core::follow;
    use tauri::Emitter;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let net = follow::Net::new();
        let mut st = follow::load();
        let f = st.items.iter_mut().find(|f| f.id == id).ok_or_else(|| format!("err.follow_unknown: {id}"))?;
        if f.system.is_some() {
            return Err(format!("err.sys_managed: {id}"));
        }
        follow::check(&net, f, &sys);
        if let Some(e) = &f.error {
            return Err(e.clone());
        }
        let a1 = app.clone();
        let say = move |k: &str, d: &str| {
            let _ = a1.emit("follow-step", serde_json::json!({ "key": k, "detail": d }));
        };
        let a2 = app.clone();
        let res = follow::install_latest(&net, f, &sys, tamga_core::install::Elevation::Pkexec, &say, move |l| {
            let _ = a2.emit("install-log", l);
        });
        follow::save(&st).map_err(err_string)?;
        res.map_err(err_string)?;
        Ok(follow_view())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ne plus suivre un logiciel (il reste installé). Confié au système : TAMGA enlève d'abord ce qu'il
/// y avait ajouté (mot de passe administrateur).
#[tauri::command]
async fn follow_remove(id: String, app: tauri::AppHandle) -> Result<FollowView, String> {
    use tamga_core::follow;
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        let mut st = follow::load();
        if st.items.iter().any(|f| f.id == id && f.system.is_some()) {
            tamga_core::sysrepo::take_back(&id, tamga_core::install::Elevation::Pkexec, move |l| {
                let _ = app.emit("install-log", l);
            })
            .map_err(err_string)?;
        }
        st.items.retain(|f| f.id != id);
        let _ = std::fs::remove_file(follow::dir().join("cles").join(format!("{id}.key")));
        follow::save(&st).map_err(err_string)?;
        if st.items.is_empty() {
            let _ = follow::schedule(false);
        }
        Ok(follow_view())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Confie un logiciel suivi au gestionnaire de mises à jour du système (mot de passe administrateur).
/// Lignes affichées par les commandes envoyées à l'interface (« install-log »).
#[tauri::command]
async fn follow_system(id: String, app: tauri::AppHandle, state: State<'_, AppState>) -> Result<FollowView, String> {
    use tamga_core::follow;
    use tauri::Emitter;
    let sys = system(&state);
    tauri::async_runtime::spawn_blocking(move || {
        let net = follow::Net::new();
        let mut st = follow::load();
        let f = st.items.iter_mut().find(|f| f.id == id).ok_or_else(|| format!("err.follow_unknown: {id}"))?;
        if f.system.is_none() {
            let mode = tamga_core::sysrepo::handover(&net, f, &sys, tamga_core::install::Elevation::Pkexec, move |l| {
                let _ = app.emit("install-log", l);
            })
            .map_err(err_string)?;
            f.system = Some(mode);
            follow::save(&st).map_err(err_string)?;
        }
        Ok(follow_view())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Reprend un logiciel confié au système : TAMGA enlève ce qu'il y avait ajouté et s'occupe de nouveau
/// de ses mises à jour (le logiciel reste installé).
#[tauri::command]
async fn follow_take_back(id: String, app: tauri::AppHandle) -> Result<FollowView, String> {
    use tamga_core::follow;
    use tauri::Emitter;
    tauri::async_runtime::spawn_blocking(move || {
        let mut st = follow::load();
        let f = st.items.iter_mut().find(|f| f.id == id).ok_or_else(|| format!("err.follow_unknown: {id}"))?;
        tamga_core::sysrepo::take_back(&id, tamga_core::install::Elevation::Pkexec, move |l| {
            let _ = app.emit("install-log", l);
        })
        .map_err(err_string)?;
        f.system = None;
        follow::save(&st).map_err(err_string)?;
        Ok(follow_view())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Réglage : installer les mises à jour automatiquement (sinon TAMGA prévient).
#[tauri::command]
fn follow_set_auto(auto: bool) -> Result<FollowView, String> {
    let mut st = tamga_core::follow::load();
    st.auto_install = auto;
    tamga_core::follow::save(&st).map_err(err_string)?;
    Ok(follow_view())
}
