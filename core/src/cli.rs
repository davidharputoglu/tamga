//! Mode ligne de commande : `tamga analyze|deps|convert …`
//! Command-line mode.

use crate::convert::{self, ConvertOptions, MetaOverride};
use crate::deps::{self, Status, TargetDistro};
use crate::distro::SystemInfo;
use crate::model::Format;
use anyhow::{bail, Context, Result};
use std::path::PathBuf;

pub const USAGE: &str = "\
TAMGA — convertisseur de paquets Linux et installateurs Windows / Linux package converter and Windows installer maker

Utilisation / Usage : tamga <commande> [options]

  convert    convertit des paquets / convert packages            (deb rpm arch sh appimage snap flatpak…)
  analyze    montre le contenu d'un paquet / show what a package contains
  deps       dépendances du paquet converti / dependencies of the converted package
  install    installe plusieurs paquets d'un coup (dossier, fichiers, archive) / install several packages at once
  installed  logiciels installés sur cet ordinateur / installed software
  repack     refait le fichier d'installation d'un logiciel installé / rebuild an installed program's package
  folder     fait un paquet du dossier d'un programme / package a program folder
  capture    installation capturée (code source, script .sh), comme checkinstall / captured installation
  repair     répare un paquet : ajoute les dépendances oubliées (reparer) / add a package's missing dependencies
  port       Windows : rend un programme portable, sur une clé USB (TamgaPort) / make a program portable
  suivre     suit un logiciel et installe ses mises à jour (follow) / follow software and its updates
  appimages  met à jour vos AppImage / update your AppImages
  disque     graver, copier, convertir des images de disque (disc) / burn, copy, convert disc images
  installer  tous les installateurs d'un programme Java / all installers of a Java program
  windows    installateur Windows (setup.exe) et version portable / Windows installer and portable version
  jar        récupère le programme Java d'un paquet / extract the Java program of a package
  system     ce que TAMGA sait de cet ordinateur / what TAMGA knows about this computer
  update     met TAMGA à jour / update TAMGA

  --verbose, -v   affiche tout ce que fait TAMGA / show everything TAMGA does
  --version       version de TAMGA / TAMGA's version

Aide d'une commande / help for one command : tamga help <commande>   (ex. tamga help capture)
Guide complet / full guide : man tamga
  https://github.com/davidharputoglu/tamga/blob/main/docs/CLI.md
";

/// Langue de l'aide : celle du terminal (LANGUAGE, LC_ALL, LC_MESSAGES, LANG), sinon celle choisie
/// dans la fenêtre de TAMGA, sinon l'anglais.
fn help_lang() -> String {
    for v in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(l) = std::env::var(v) {
            let l = l.split(':').next().unwrap_or("").to_lowercase();
            if !l.is_empty() && l != "c" && !l.starts_with("c.") && l != "posix" {
                return l;
            }
        }
    }
    crate::prefs::read().get("tamga-lang").and_then(|v| v.as_str()).unwrap_or("en").to_lowercase()
}

/// Commandes reconnues (pour savoir si le programme doit rester en mode texte).
pub fn is_cli_command(arg: &str) -> bool {
    matches!(
        arg,
        "analyze" | "deps" | "convert" | "installer" | "jar" | "windows" | "system" | "update" | "installed" | "repack" | "install" | "folder" | "capture" | "repair" | "reparer" | "réparer" | "suivre" | "follow" | "appimages" | "disque" | "disc" | "cle" | "clé" | "usb" | "port" | "--version" | "-V" | "--help-cli" | "--help" | "-h" | "help"
    )
}

struct Args {
    cmd: String,
    file: Option<PathBuf>,
    to: Option<Format>,
    out: Option<PathBuf>,
    distro: TargetDistro,
    scripts: bool,
    online: bool,
    usrmerge: bool,
    meta: MetaOverride,
    json: bool,
    help: bool,
    snap_strict: bool,
    dest: Option<String>,
    compress: Option<String>,
    install: bool,
    bundle: bool,
    verbose: bool,
    bump: bool,
    /// « tamga repair » : même format, dépendances oubliées ajoutées.
    repair: bool,
    fixperms: bool,
    folder: bool,
    test: bool,
    with_java: bool,
    allow_installer: bool,
    files: Vec<PathBuf>,
    /// Commande « installer » : formats demandés, et choix de l'assistant.
    targets: Vec<String>,
    choices: crate::java::JarChoices,
    /// Commande « windows » : programme principal (dans un dossier).
    main_exe: Option<String>,
    /// Commande « update » : seulement chercher ; installer sans question.
    check: bool,
    yes: bool,
    /// Commande « capture » : préparation et installation.
    build_cmd: Option<String>,
    run_cmd: Option<String>,
    /// Commande « capture » : installer tout de suite (un seul mot de passe), au lieu d'écrire le paquet.
    install_now: bool,
}

fn parse(args: &[String]) -> Result<Args> {
    let mut a = Args {
        cmd: args.first().cloned().unwrap_or_default(),
        file: None,
        to: None,
        out: None,
        distro: TargetDistro::ThisSystem,
        scripts: false,
        online: false,
        usrmerge: true,
        meta: MetaOverride::default(),
        json: false,
        help: false,
        snap_strict: false,
        dest: None,
        compress: None,
        install: false,
        bundle: true,
        verbose: false,
        bump: false,
        repair: false,
        fixperms: false,
        folder: false,
        test: false,
        with_java: false,
        allow_installer: false,
        files: Vec::new(),
        targets: Vec::new(),
        choices: Default::default(),
        main_exe: None,
        check: false,
        yes: false,
        build_cmd: None,
        run_cmd: None,
        install_now: false,
    };
    let mut i = 1;
    let val = |i: &mut usize| -> Result<String> {
        *i += 1;
        args.get(*i).cloned().context("valeur manquante / missing value")
    };
    while i < args.len() {
        match args[i].as_str() {
            "--to" => a.to = Some(Format::parse(&val(&mut i)?).context("format inconnu (deb, rpm, arch, sh, appimage, snap, flatpak, slack, tar, slp)")?),
            "--compress" => a.compress = Some(val(&mut i)?),
            "--install" => a.install = true,
            "--out" | "-o" => a.out = Some(PathBuf::from(val(&mut i)?)),
            "--distro" => a.distro = TargetDistro::parse(&val(&mut i)?).context("distribution inconnue")?,
            "--scripts" => a.scripts = true,
            "--online" => a.online = true,
            "--no-bundle" => a.bundle = false,
            "--verbose" | "-v" => a.verbose = true,
            "--arch" | "--target" => a.meta.arch = Some(val(&mut i)?),
            "--bump" => a.bump = true,
            "--fixperms" => a.fixperms = true,
            "--snap-strict" => a.snap_strict = true,
            "--folder" | "--generate" => a.folder = true,
            "--test" => a.test = true,
            "--with-java" => a.with_java = true,
            "--allow-installer" => a.allow_installer = true,
            "--no-usrmerge" => a.usrmerge = false,
            "--json" => a.json = true,
            "--help" | "-h" => a.help = true,
            "--check" => a.check = true,
            "--yes" | "-y" => a.yes = true,
            "--name" => a.meta.name = Some(val(&mut i)?),
            "--version" => a.meta.version = Some(val(&mut i)?),
            "--release" => a.meta.release = Some(val(&mut i)?),
            "--for" => a.targets.extend(val(&mut i)?.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty())),
            "--title" => a.choices.title = Some(val(&mut i)?),
            "--icon" => a.choices.icon_path = Some(val(&mut i)?),
            "--category" => a.choices.category = Some(val(&mut i)?),
            "--publisher" => a.choices.publisher = Some(val(&mut i)?),
            "--license" => a.choices.license_path = Some(val(&mut i)?),
            "--exe" => a.main_exe = Some(val(&mut i)?),
            "--dest" => a.dest = Some(val(&mut i)?),
            "--build" => a.build_cmd = Some(val(&mut i)?),
            "--run" => a.run_cmd = Some(val(&mut i)?),
            "--installer" => a.install_now = true,
            "--languages" => a.choices.win_languages = val(&mut i)?.split(',').map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
            "--summary" => a.choices.summary = Some(val(&mut i)?),
            "--url" => a.choices.url = Some(val(&mut i)?),
            s if s.starts_with('-') => bail!("option inconnue : {s}\n\n{USAGE}"),
            s => {
                a.files.push(PathBuf::from(s));
                if a.file.is_none() {
                    a.file = Some(PathBuf::from(s));
                }
            }
        }
        i += 1;
    }
    Ok(a)
}

fn status_label(s: Status) -> &'static str {
    match s {
        Status::Installed => "installé / installed",
        Status::Available => "disponible / available",
        Status::Estimated => "estimé / estimated",
        Status::Missing => "INTROUVABLE / NOT FOUND",
        Status::Skipped => "ignoré / skipped",
        Status::Bundled => "FOURNIE / BUNDLED",
    }
}

/// Progression des recherches en ligne, sur la sortie d'erreur.
fn cli_progress() -> crate::repos::Progress {
    std::sync::Arc::new(|key: &str, detail: &str| {
        if crate::journal::on() {
            crate::journal::write("progression", &format!("{key} {detail}"));
            return;
        }
        let what = match key {
            "bundle.search" => "Recherche / looking for",
            "bundle.index" => "Liste des paquets / package list",
            "bundle.download" => "Téléchargement / download",
            "bundle.java" => "Java à inclure / bundled Java",
            "multi.converting" => "Conversion / converting",
            "install4j.running" => "Installateur lancé en mode silencieux / running installer unattended",
            "wizard.building" => "Fabrication / building",
            _ => key,
        };
        eprintln!("… {what} : {detail}");
    })
}

/// Convertit un paquet (ou un dossier de construction) selon les options de la ligne de commande.
fn convert_one(a: &Args, f: &std::path::Path, to: Format, sys: &SystemInfo) -> Result<()> {
    let lo = convert::LoadOptions { allow_installer: a.allow_installer, progress: Some(cli_progress()), ..Default::default() };
    let pkg = convert::load_with(f, &lo)?;
    if pkg.format == to && !f.is_dir() && pkg.meta.java.is_none() && !pkg.warnings.iter().any(|w| w == "warn.install4j_ran" || w == "warn.izpack_ran") {
        bail!("le paquet est déjà au format {}", to.label());
    }
    let out = a.out.clone().unwrap_or_else(|| f.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from(".")));
    convert_pkg(a, &pkg, f, to, sys, out)
}

/// Convertit un paquet déjà chargé (fichier, dossier ou logiciel installé).
fn convert_pkg(a: &Args, pkg: &crate::model::Package, f: &std::path::Path, to: Format, sys: &SystemInfo, out: PathBuf) -> Result<()> {
    let (_, elf) = convert::analyze(pkg, f);
    let mut meta = a.meta.clone();
    if a.bump {
        let cur = meta.release.clone().unwrap_or_else(|| pkg.meta.release.clone());
        meta.release = Some(crate::version::bump_release(&cur));
    }
    let out = if out.as_os_str().is_empty() { PathBuf::from(".") } else { out };
    // Plusieurs paquets : --out est toujours un dossier.
    let out = if a.files.len() > 1 && !out.is_dir() {
        std::fs::create_dir_all(&out)?;
        out
    } else {
        out
    };
    let opts = ConvertOptions {
        format: to,
        distro: a.distro,
        meta,
        deps: None,
        include_scripts: a.scripts,
        usrmerge: a.usrmerge,
        online: a.online,
        output: out,
        compression: a.compress.clone(),
        bundle: a.bundle,
        bundled: None,
        fixperms: a.fixperms,
        as_folder: a.folder,
        java_bundle: a.with_java,
        snap_strict: a.snap_strict,
        repair: a.repair,
    };
    let r = convert::convert_with_progress(pkg, &elf, &opts, sys, Some(cli_progress()))?;
    println!("{}", r.path);
    if a.repair {
        eprintln!("Dépendances ajoutées / added dependencies : {}", r.added.join(", "));
    }
    for b in &r.bundled {
        eprintln!("Fournie avec le paquet / bundled : {b}");
    }
    for w in &r.warnings {
        eprintln!("{} {}", warn_label(), say(w));
    }
    if a.folder {
        eprintln!("Dossier de construction / build folder. Ensuite / then : {}", r.install_command);
        return Ok(());
    }
    if a.test {
        let rep = crate::check::check(std::path::Path::new(&r.path), to, sys);
        eprintln!("Vérification / check : {} erreur(s) / error(s), {} avertissement(s) / warning(s)", rep.errors, rep.warnings);
        for l in &rep.lines {
            eprintln!("  [{}] {}", l.level, l.text);
        }
    }
    if a.install {
        let plan = crate::install::plan(to, std::path::Path::new(&r.path), sys, crate::install::Elevation::Sudo)?;
        eprintln!("→ {}", plan.display);
        let code = crate::install::run(&plan, |l| eprintln!("{l}"))?;
        if code != 0 {
            bail!("l'installation a échoué (code {code})");
        }
        eprintln!("Installation terminée / installed.");
    } else {
        eprintln!("Installation : {}", r.install_command);
    }
    Ok(())
}

/// « tamga port start|debut », « tamga port finish|fin [--out E:\] [--name N] [--exe X.exe] »,
/// « tamga port list|liste <clé> » : TamgaPort (Windows).
fn port_cmd(a: &Args) -> Result<()> {
    use crate::port;
    let action = a.file.as_ref().map(|f| f.to_string_lossy().to_lowercase()).unwrap_or_default();
    match action.as_str() {
        "start" | "debut" | "début" => {
            port::start()?;
            eprintln!("État de Windows noté / Windows state saved. Installez maintenant le programme comme d'habitude, puis / now install the program as usual, then :");
            eprintln!("  tamga port finish --out E:\\");
            Ok(())
        }
        "finish" | "fin" => {
            let f = port::finish()?;
            println!("{}  {}  ({})", f.name, f.version, f.publisher);
            println!("Dossier / folder : {}", f.install_dir);
            for e in &f.exes {
                println!("Programme : {e}");
            }
            for d in &f.data {
                println!("Données / data : %{}%\\{}", d.base.env(), d.rel);
            }
            for k in &f.registry {
                println!("Registre / registry : {k}");
            }
            for l in &f.left {
                eprintln!("Non emporté / not taken : {l}");
            }
            let Some(out) = a.out.clone() else {
                eprintln!("Pour le ranger sur la clé / to put it on the drive : tamga port finish --out E:\\");
                return Ok(());
            };
            let exe = match &a.main_exe {
                Some(x) if x.contains('\\') || x.contains('/') => x.clone(),
                Some(x) => f.exes.iter().find(|e| e.to_lowercase().ends_with(&format!("\\{}", x.to_lowercase()))).cloned().with_context(|| format!("--exe {x} : programme introuvable / not found"))?,
                None => f.exes.first().cloned().context("err.port_nothing")?,
            };
            let c = port::Choices { name: a.meta.name.clone().unwrap_or_default(), exe, out: out.to_string_lossy().to_string() };
            let dir = port::build(&f, &c, &|_, d| eprintln!("… {d}"))?;
            println!("{}", dir.display());
            Ok(())
        }
        "list" | "liste" => {
            let root = a.files.get(1).cloned().or_else(|| a.out.clone()).context("tamga port list E:\\")?;
            for (d, app) in port::list(&root) {
                println!("{}  {}  → {}", app.name, app.version, d.join("App").join(&app.exe).display());
            }
            Ok(())
        }
        _ => bail!("tamga port start | finish [--out E:\\] [--name N] [--exe X.exe] | list E:\\"),
    }
}

/// Lance le mode texte. Retourne le code de sortie.
pub fn run(args: &[String]) -> i32 {
    // « tamga analyze … | head » : quand le programme qui lit s'arrête, TAMGA s'arrête sans
    // erreur (au lieu d'un plantage « Broken pipe »).
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let p = info.payload();
        let msg = p.downcast_ref::<String>().map(String::as_str).or_else(|| p.downcast_ref::<&str>().copied()).unwrap_or("");
        if msg.contains("Broken pipe") || msg.contains("os error 32") || msg.contains("os error 232") {
            std::process::exit(0);
        }
        default_hook(info);
    }));
    match run_inner(args) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("TAMGA : {}", explain(&format!("{e:#}")));
            1
        }
    }
}

fn run_inner(args: &[String]) -> Result<()> {
    // « tamga suivre … » / « tamga follow … » : ses propres options (voir follow_cmd).
    if let Some(c @ ("suivre" | "follow")) = args.first().map(String::as_str) {
        if args.iter().any(|x| x == "--help" || x == "-h") {
            // Sans passer par parse() : « --paquet », « --cle »… n'y sont pas connues.
            print!("{}", crate::clihelp::help(c, &help_lang()).unwrap_or_else(|| USAGE.to_string()));
            return Ok(());
        }
        return follow_cmd(&args[1..]);
    }
    // « tamga disque … » / « tamga disc … » : graver et copier.
    if let Some(c @ ("disque" | "disc")) = args.first().map(String::as_str) {
        if args.iter().any(|x| x == "--help" || x == "-h") {
            print!("{}", crate::clihelp::help(c, &help_lang()).unwrap_or_else(|| USAGE.to_string()));
            return Ok(());
        }
        return disc_cmd(&args[1..]);
    }
    // « tamga cle … » / « tamga usb … » : une image sur une clé USB.
    if let Some(c @ ("cle" | "clé" | "usb")) = args.first().map(String::as_str) {
        if args.iter().any(|x| x == "--help" || x == "-h") {
            print!("{}", crate::clihelp::help(if c == "usb" { "usb" } else { "cle" }, &help_lang()).unwrap_or_else(|| USAGE.to_string()));
            return Ok(());
        }
        return usb_cmd(&args[1..]);
    }
    // « tamga appimages … » : mettre à jour ses AppImage.
    if let Some(c @ "appimages") = args.first().map(String::as_str) {
        if args.iter().any(|x| x == "--help" || x == "-h") {
            print!("{}", crate::clihelp::help(c, &help_lang()).unwrap_or_else(|| USAGE.to_string()));
            return Ok(());
        }
        return appimages_cmd(&args[1..]);
    }
    let a = parse(args)?;
    if a.verbose {
        // Sur la sortie d'erreur, et aussi dans ~/.cache/tamga/journal.log
        let _ = crate::journal::enable(true, true);
    }
    let sys = SystemInfo::detect();
    crate::vlog!("système", "{} {} — famille {:?}, {} , glibc {}, outils : {}", sys.name, sys.version_id, sys.family, sys.arch, sys.glibc.clone().unwrap_or_default(), sys.tools.join(", "));
    match a.cmd.as_str() {
        "--version" | "-V" => {
            println!("TAMGA {}", crate::TAMGA_VERSION);
            Ok(())
        }
        "--help-cli" | "--help" | "-h" | "help" => {
            // « tamga help capture » : l'aide de cette commande, dans la langue du système.
            match a.file.as_ref().map(|f| f.to_string_lossy().to_string()) {
                Some(c) => match crate::clihelp::help(&c, &help_lang()) {
                    Some(t) => print!("{t}"),
                    None => bail!("commande inconnue / unknown command : {c}\n\n{USAGE}"),
                },
                None => print!("{USAGE}"),
            }
            Ok(())
        }
        c if a.help => {
            // « tamga capture --help »
            match crate::clihelp::help(c, &help_lang()) {
                Some(t) => print!("{t}"),
                None => print!("{USAGE}"),
            }
            Ok(())
        }
        "update" => update(&a),
        "installed" if cfg!(windows) => {
            // Windows : la liste « Applications » (registre).
            let l = crate::winapps::list()?;
            if a.json {
                println!("{}", serde_json::to_string_pretty(&l)?);
                return Ok(());
            }
            for i in &l {
                println!("{}  {}  {}  {}", i.name, i.version, i.publisher, if i.location.is_empty() { "—" } else { &i.location });
            }
            Ok(())
        }
        "installed" => {
            let l = crate::installed::list()?;
            if a.json {
                println!("{}", serde_json::to_string_pretty(&l)?);
                return Ok(());
            }
            if l.manager.is_none() {
                bail!("aucun gestionnaire de paquets reconnu (dpkg, rpm, pacman) / no known package manager");
            }
            let filter = a.file.as_ref().map(|f| f.to_string_lossy().to_lowercase());
            use std::io::Write as _;
            let mut out = std::io::stdout().lock();
            for i in &l.items {
                if let Some(f) = &filter {
                    if !i.name.to_lowercase().contains(f.as_str()) && !i.summary.to_lowercase().contains(f.as_str()) {
                        continue;
                    }
                }
                // Sortie coupée (« | head ») : on s'arrête sans erreur.
                if writeln!(out, "{}{}  {}  {}  {}", if i.app { "★ " } else { "  " }, i.id, i.version, i.arch, i.summary).is_err() {
                    break;
                }
            }
            Ok(())
        }
        "install" => {
            // Plusieurs paquets d'un coup : fichiers, dossiers ou archive (LibreOffice…).
            if a.files.is_empty() {
                bail!("{USAGE}");
            }
            let g = crate::multi::gather(&a.files, &sys)?;
            let Some(target) = g.target else { bail!("err.install_not_here") };
            if g.items.is_empty() {
                bail!("err.multi_none");
            }
            eprintln!("{} paquet(s) / package(s) :", g.items.len());
            for i in &g.items {
                eprintln!("  {}  {}  {}{}", i.name, i.version, i.arch, if i.convert { format!("  (→ {})", target.label()) } else { String::new() });
            }
            for s in &g.skipped {
                eprintln!("  ignoré / skipped : {s}");
            }
            if !a.yes && std::io::IsTerminal::is_terminal(&std::io::stdin()) {
                eprint!("Installer / install ? [O/n] ");
                let mut l = String::new();
                std::io::stdin().read_line(&mut l)?;
                if matches!(l.trim().to_lowercase().as_str(), "n" | "non" | "no") {
                    bail!("err.install_cancelled");
                }
            }
            let progress = cli_progress();
            let files = crate::multi::prepare(&g, &sys, &|k, d| progress(k, d))?;
            let plan = crate::install::plan_many(target, &files, &sys, crate::install::Elevation::Sudo)?;
            eprintln!("→ {}", plan.display);
            let code = crate::install::run(&plan, |l| eprintln!("{l}"))?;
            if code != 0 {
                bail!("l'installation a échoué (code {code})");
            }
            eprintln!("Installation terminée / installed.");
            Ok(())
        }
        "folder" => {
            // Paquet à partir du dossier d'un programme (/opt/jeu, ~/Logiciels/x…).
            let dir = a.file.clone().context(USAGE)?;
            let info = crate::capture::inspect_folder(&dir)?;
            eprintln!("Programme / program : {} {} → {}", info.title, info.version, info.dest);
            eprintln!("Lancé par / started with : {}", a.main_exe.clone().or_else(|| info.candidates.first().cloned()).unwrap_or_else(|| "—".into()));
            let choice = crate::capture::FolderChoice {
                name: a.meta.name.clone(),
                version: a.meta.version.clone(),
                main: a.main_exe.clone(),
                title: a.choices.title.clone(),
                dest: a.dest.clone(),
                menu: true,
                ..Default::default()
            };
            let pkg = crate::capture::package_folder(&dir, &choice)?;
            let to = a.to.unwrap_or_else(|| crate::multi::system_format(&sys).unwrap_or(Format::Deb));
            let out = a.out.clone().unwrap_or_else(crate::installed::default_dir);
            let mut a2 = a;
            a2.meta.name = None;
            a2.meta.version = None;
            convert_pkg(&a2, &pkg, &dir, to, &sys, out)
        }
        "capture" => {
            // Installation capturée (comme checkinstall) : code source ou script .sh, ou lien vers un
            // code source (projet GitHub, GitLab, Codeberg, archive, dépôt git), téléchargé d'abord.
            let mut src = a.file.clone().context(USAGE)?;
            let mut fetched_version = None;
            let given = src.to_string_lossy().to_string();
            if crate::sourcefetch::is_link(&given) {
                let net = crate::follow::Net::new();
                let f = crate::sourcefetch::fetch(&given, &net, &|k, d| {
                    if k != "source.progress" {
                        eprintln!("→ {d}");
                    }
                })?;
                eprintln!("Code source / source code : {}", f.dir.display());
                fetched_version = f.version.clone();
                src = f.dir;
            }
            let mut g = crate::capture::guess(&src)?;
            if let Some(v) = fetched_version {
                g.version = v;
            }
            // --installer : tout en une fois, un seul mot de passe, puis le programme est installé.
            if (a.install || a.install_now) && !a.json {
                let c = crate::capture::SourceChoices { name: a.meta.name.clone(), version: a.meta.version.clone(), build: a.build_cmd.clone(), install: a.run_cmd.clone() };
                let r = crate::capture::install_from_source(&g, &c, &sys, crate::install::Elevation::Sudo, &|k, d| eprintln!("→ {k} : {d}"), &|l| eprintln!("{l}"))?;
                eprintln!("Installé / installed : {} {} ({})", r.name, r.version, r.file);
                for p in &r.programs {
                    println!("{p}");
                }
                return Ok(());
            }
            // --json : ce que TAMGA a compris du projet, sans rien lancer.
            if a.json {
                println!("{}", serde_json::to_string_pretty(&g)?);
                return Ok(());
            }
            let build = a.build_cmd.clone().unwrap_or(g.build.clone());
            let run = a.run_cmd.clone().unwrap_or(g.install.clone());
            let name = a.meta.name.clone().unwrap_or(g.name.clone());
            let version = a.meta.version.clone().unwrap_or(g.version.clone());
            eprintln!("{} {} ({})", name, version, g.kind);
            let wd = PathBuf::from(&g.workdir);
            let log = |l: String| eprintln!("{l}");
            // Outils et bibliothèques qui manquent : installés d'abord (sur demande, ou avec --yes).
            let mut install_missing = a.yes;
            if !g.needs.is_empty() {
                eprintln!("À installer d'abord / to install first :");
                for w in &g.needs {
                    eprintln!("  {}  ({})", w.need.label(), w.from);
                }
                install_missing = ask_yes("Les installer / install them ?", a.yes)?;
                if install_missing {
                    if let Some(m) = crate::sysrepo::Manager::detect(&sys) {
                        let needs: Vec<crate::builddeps::Need> = g.needs.iter().map(|w| w.need.clone()).collect();
                        let left = crate::builddeps::install(&needs, m, crate::install::Elevation::Sudo, |l| eprintln!("{l}"))?;
                        if !left.is_empty() {
                            eprintln!("{} {}", warn_label(), say(&format!("warn.capture_missing_tools: {}", left.iter().map(|n| n.label()).collect::<Vec<_>>().join(", "))));
                        }
                    }
                }
            }
            if !build.trim().is_empty() {
                eprintln!("→ préparation / build : {build}");
                crate::capture::build_with_deps(&wd, &build, install_missing, crate::install::Elevation::Sudo, &log)?;
            }
            // Java (Gradle, Maven) : le .jar fabriqué est un programme Java, que TAMGA sait empaqueter.
            if let Some(pattern) = &g.artifact {
                let jar = crate::capture::find_artifact(&wd, pattern)?;
                eprintln!("→ programme Java / Java program : {}", jar.display());
                let pkg = convert::load(&jar)?;
                let to = a.to.unwrap_or_else(|| crate::multi::system_format(&sys).unwrap_or(Format::Deb));
                let out = a.out.clone().unwrap_or_else(crate::installed::default_dir);
                return convert_pkg(&a, &pkg, &jar, to, &sys, out);
            }
            eprintln!("→ installation capturée / captured install : {run}");
            let stage = crate::capture::run_capture(&wd, &run, crate::install::Elevation::Sudo, &log)?;
            let pkg = crate::capture::collect(&stage, &wd, &name, &version);
            crate::capture::cleanup(&stage);
            let mut pkg = pkg?;
            // Python : les modules demandés par le projet deviennent des dépendances du paquet.
            if g.kind == "python" && !g.python_requires.is_empty() {
                pkg.meta.depends.extend(crate::capture::python_depends(&g.python_requires, &sys));
                pkg.meta.dep_family = sys.family;
            }
            for w in &pkg.warnings {
                eprintln!("{} {}", warn_label(), say(w));
            }
            let to = a.to.unwrap_or_else(|| crate::multi::system_format(&sys).unwrap_or(Format::Deb));
            let out = a.out.clone().unwrap_or_else(crate::installed::default_dir);
            let mut a2 = a;
            a2.meta.name = None;
            a2.meta.version = None;
            convert_pkg(&a2, &pkg, &src, to, &sys, out)
        }
        "repack" => {
            let id = a.file.as_ref().context(USAGE)?.to_string_lossy().to_string();
            let pkg = crate::installed::load(&id)?;
            let to = a.to.unwrap_or(pkg.format);
            if !to.writable() {
                bail!("format non disponible / format not available");
            }
            for w in &pkg.warnings {
                eprintln!("{} {}", warn_label(), say(w));
            }
            let pseudo = crate::installed::default_dir().join(format!("{}.installed", pkg.meta.name));
            let out = a.out.clone().unwrap_or_else(crate::installed::default_dir);
            convert_pkg(&a, &pkg, &pseudo, to, &sys, out)
        }
        "system" => {
            println!("{}", serde_json::to_string_pretty(&sys)?);
            Ok(())
        }
        "analyze" => {
            let f = a.file.context(USAGE)?;
            let lo = convert::LoadOptions { allow_installer: a.allow_installer, progress: Some(cli_progress()), ..Default::default() };
            let pkg = convert::load_with(&f, &lo)?;
            let (an, _) = convert::analyze(&pkg, &f);
            if a.json {
                println!("{}", serde_json::to_string_pretty(&an)?);
                return Ok(());
            }
            let m = &an.meta;
            println!("Paquet / Package : {} {} ({}) — {}", m.name, m.version, m.arch, an.format.label());
            println!("Résumé / Summary : {}", m.summary);
            println!("Fichiers / Files : {} ({} octets)", an.file_count, an.installed_size);
            println!("Binaires ELF     : {}", an.elf.elf_files);
            if let Some(g) = &an.elf.glibc {
                println!("glibc minimale   : {g}");
            }
            println!("Dépendances déclarées / declared:");
            for d in &m.depends {
                println!("  - {}", d.display());
            }
            println!("Bibliothèques utilisées / libraries used:");
            for l in an.elf.needed.keys() {
                println!("  - {l}");
            }
            if an.has_scripts {
                println!("Scripts d'installation : oui / yes");
            }
            if let Some(sg) = &an.signature {
                if sg.valid {
                    println!("Signée par / signed by : {} ({}) — vérifiée / verified", sg.signer, sg.fingerprint);
                } else {
                    println!("{} Signature : ne correspond pas au fichier / does not match the file ({})", warn_label(), sg.fingerprint);
                }
            }
            for w in &an.warnings {
                println!("{} {}", warn_label(), say(w));
            }
            Ok(())
        }
        "deps" => {
            let f = a.file.context(USAGE)?;
            let to = a.to.context("--to <deb|rpm|arch|sh|appimage|snap|flatpak|slack|tar|slp>")?;
            let lo = convert::LoadOptions { allow_installer: a.allow_installer, progress: Some(cli_progress()), ..Default::default() };
            let pkg = convert::load_with(&f, &lo)?;
            let (_, elf) = convert::analyze(&pkg, &f);
            let items = convert::resolve_deps(&pkg, &elf, to, a.distro, a.online, a.bundle, a.with_java, &sys, Some(cli_progress()));
            if a.json {
                println!("{}", serde_json::to_string_pretty(&items)?);
                return Ok(());
            }
            for i in &items {
                println!(
                    "{:<45} → {:<40} [{}] {}",
                    i.source,
                    i.target.as_ref().map(|t| t.display_std()).unwrap_or_else(|| "—".into()),
                    status_label(i.status),
                    i.detail.clone().unwrap_or_default()
                );
                if let Some(n) = &i.needed_by {
                    println!("{:<45}   (← {n})", "");
                }
            }
            if deps::has_missing(&items) {
                println!("\nCertaines dépendances sont introuvables / some dependencies were not found.");
            }
            Ok(())
        }
        "windows" => {
            let f = a.file.clone().context(USAGE)?;
            let info = crate::winprog::inspect(&f, a.main_exe.as_deref())?;
            println!("Programme Windows : {} {} — {} ({}, {} fichier(s))", info.title, info.version, info.main_exe, if info.console { "ligne de commande" } else { "fenêtres" }, info.file_count);
            let mut choices = a.choices.clone();
            choices.id = a.meta.name.clone();
            choices.version = a.meta.version.clone().or(choices.version);
            let targets = if a.targets.is_empty() { vec!["win-setup".into(), "win-portable".into()] } else { a.targets.clone() };
            let out = a.out.clone().unwrap_or_else(|| f.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from(".")));
            let items = crate::winprog::build_all(&f, a.main_exe.as_deref(), &choices, &targets, &out, cli_progress(), |it| match (&it.result, &it.error) {
                (Some(r), _) => println!("{:<13} {}", it.target, r.path),
                (_, Some(e)) => eprintln!("{:<13} ÉCHEC / FAILED : {e}", it.target),
                _ => {}
            })?;
            if items.is_empty() || items.iter().any(|i| i.error.is_some()) {
                bail!("certains fichiers n'ont pas pu être créés / some files could not be built (--for win-setup,win-portable)");
            }
            Ok(())
        }
        "jar" => {
            let f = a.file.clone().context(USAGE)?;
            let lo = convert::LoadOptions { allow_installer: a.allow_installer, progress: Some(cli_progress()), ..Default::default() };
            let pkg = convert::load_with(&f, &lo)?;
            let app = crate::jarout::find(&pkg).context("err.no_java_program")?;
            println!("Programme Java / Java program : {} ({} .jar, Java ≥ {}) — {}", app.main_class, app.classpath.len(), app.min_version, app.found_in);
            let out = a.out.clone().unwrap_or_else(|| f.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from(".")));
            let r = crate::jarout::extract(&pkg, &app, &out)?;
            for w in &r.warnings {
                println!("{} {}", warn_label(), say(w));
            }
            println!("{} ({} octets) — java -jar {}", r.path, r.size, r.path);
            Ok(())
        }
        "installer" => {
            let f = a.file.clone().context(USAGE)?;
            let mut choices = a.choices.clone();
            choices.id = a.meta.name.clone();
            choices.version = a.meta.version.clone();
            // --arch : machine visée quand Java est inclus (ex. aarch64 pour un Raspberry Pi 64 bits).
            choices.machine = a.meta.arch.clone();
            let targets = if a.targets.is_empty() { vec!["deb".into(), "rpm".into(), "arch".into(), "sh".into()] } else { a.targets.clone() };
            for t in &targets {
                if crate::java::wizard_target(t).is_none() && crate::java::wizard_windows(t).is_none() {
                    bail!("--for : format inconnu « {t} » (deb, rpm, rpm-suse, arch, sh, tar, win-setup, win-portable)");
                }
            }
            let out = a.out.clone().unwrap_or_else(|| f.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from(".")));
            std::fs::create_dir_all(&out)?;
            let items = crate::java::build_installers(&f, &choices, a.with_java, &targets, &out, &sys, cli_progress(), |it| {
                match (&it.result, &it.error) {
                    (Some(r), _) => println!("{:<9} {}", it.target, r.path),
                    (_, Some(e)) => eprintln!("{:<9} ÉCHEC / FAILED : {e}", it.target),
                    _ => {}
                }
            })?;
            if items.iter().any(|i| i.error.is_some()) {
                bail!("certains installateurs n'ont pas pu être créés / some installers could not be built");
            }
            Ok(())
        }
        "convert" => {
            if a.files.is_empty() {
                bail!("{USAGE}");
            }
            let to = a.to.context("--to <deb|rpm|arch|sh|appimage|snap|flatpak|slack|tar|slp>")?;
            if !to.writable() {
                bail!("TAMGA sait lire les paquets Solaris mais pas en fabriquer");
            }
            if cfg!(windows) {
                // Conversion depuis Windows : ce qui ne peut se faire que sur l'ordinateur Linux.
                windows_note();
            }
            if a.files.len() > 1 && (a.meta.name.is_some() || a.meta.version.is_some()) {
                bail!("--name et --version ne s'appliquent qu'à un seul paquet / only for a single package");
            }
            // Plusieurs paquets : chacun est converti, et un échec n'arrête pas les autres.
            let total = a.files.len();
            let mut failed = 0;
            for (n, f) in a.files.iter().enumerate() {
                if total > 1 {
                    eprintln!("\n[{}/{}] {}", n + 1, total, f.display());
                }
                match convert_one(&a, f, to, &sys) {
                    Ok(()) => {}
                    Err(e) => {
                        // Un seul paquet : l'erreur est expliquée une fois, à la fin.
                        if total == 1 {
                            return Err(e);
                        }
                        failed += 1;
                        eprintln!("TAMGA : {}: {}", f.display(), explain(&format!("{e:#}")));
                    }
                }
            }
            if total > 1 {
                eprintln!("\n{} réussi(s) / succeeded, {} échec(s) / failed", total - failed, failed);
                if failed > 0 {
                    bail!("{failed} paquet(s) non converti(s)");
                }
            }
            Ok(())
        }
        "port" => port_cmd(&a),
        "repair" | "reparer" | "réparer" => {
            // Même format : seules les dépendances changent (et la révision, + 1).
            if a.files.is_empty() {
                bail!("{USAGE}");
            }
            let mut a = a;
            a.repair = true;
            let total = a.files.len();
            let mut failed = 0;
            for (n, f) in a.files.iter().enumerate() {
                if total > 1 {
                    eprintln!("\n[{}/{}] {}", n + 1, total, f.display());
                }
                let run = || -> Result<()> {
                    let lo = convert::LoadOptions { progress: Some(cli_progress()), ..Default::default() };
                    let pkg = convert::load_with(f, &lo)?;
                    let out = a.out.clone().unwrap_or_else(|| f.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| PathBuf::from(".")));
                    // --out sans extension de paquet : un dossier (créé s'il le faut).
                    let file_like = out.extension().and_then(|e| e.to_str()).is_some_and(|e| matches!(e, "deb" | "rpm" | "zst" | "xz" | "pkg"));
                    if !out.exists() && !file_like {
                        std::fs::create_dir_all(&out)?;
                    }
                    convert_pkg(&a, &pkg, f, pkg.format, &sys, out)
                };
                if let Err(e) = run() {
                    if total == 1 {
                        return Err(e);
                    }
                    failed += 1;
                    eprintln!("TAMGA : {}: {}", f.display(), explain(&format!("{e:#}")));
                }
            }
            if failed > 0 {
                bail!("{failed} paquet(s) non réparé(s) / not repaired");
            }
            Ok(())
        }
        _ => {
            print!("{USAGE}");
            Ok(())
        }
    }
}

fn method_label(m: crate::update::Method) -> &'static str {
    use crate::update::Method;
    match m {
        Method::Deb => "paquet .deb / .deb package",
        Method::Rpm => "paquet .rpm / .rpm package",
        Method::Sh => "installateur .sh / .sh installer",
        Method::AppImage => "AppImage",
        Method::WinSetup => "installation Windows / Windows setup",
        Method::WinPortable => "version portable / portable version",
        Method::Manual => "copie manuelle / manual copy",
    }
}

/// `tamga update` : cherche une nouvelle version et l'installe.
fn update(a: &Args) -> Result<()> {
    use crate::update;
    let c = update::check()?;
    if a.json {
        println!("{}", serde_json::to_string_pretty(&c)?);
        return Ok(());
    }
    let cur = &c.current;
    let commit = |s: &str| if s.is_empty() { String::new() } else { format!(", {}", &s[..s.len().min(7)]) };
    println!("TAMGA {} (construction / build {}{}) — {}", cur.version, cur.build, commit(&cur.commit), method_label(cur.method));
    println!("Publiée / published : TAMGA {} (construction / build {}{})", c.latest.version, c.latest.build, commit(&c.latest.commit));
    if !c.newer {
        println!("TAMGA est à jour / TAMGA is up to date.");
        return Ok(());
    }
    let Some(asset) = c.asset.clone() else {
        println!("Nouvelle version disponible / new version available : {}", c.page);
        println!("Cette copie de TAMGA ne peut pas se mettre à jour seule / this copy cannot update itself.");
        return Ok(());
    };
    if a.check {
        println!("Nouvelle version disponible / new version available : {asset}");
        return Ok(());
    }
    if !a.yes {
        eprint!("Installer {asset} ? / Install {asset}? [O/n] ");
        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        if matches!(line.trim().to_lowercase().as_str(), "n" | "no" | "non" | "h" | "hayır" | "hayir") {
            return Ok(());
        }
    }
    let mut shown = u64::MAX;
    let mut progress = |done: u64, total: u64| {
        if let Some(pct) = (done * 100).checked_div(total) {
            if pct != shown {
                shown = pct;
                eprint!("\rTéléchargement / download : {pct} %");
            }
        }
    };
    let file = update::download(&c, &mut progress)?;
    eprintln!();
    update::install(&c, &file, crate::install::Elevation::Sudo, |l| println!("{l}"))?;
    println!("Mise à jour installée / update installed : TAMGA {} (construction / build {}).", c.latest.version, c.latest.build);
    Ok(())
}

/// Sous Windows, avant une conversion : ce qui ne peut se faire que sur l'ordinateur Linux.
fn windows_note() {
    let l = help_lang();
    let t = |k: &str| crate::messages::text(k, &l).unwrap_or("").to_string();
    eprintln!("── {} ──", t("winconv.title"));
    eprintln!("{}", t("winconv.intro"));
    for k in ["winconv.l1", "winconv.l2", "winconv.l3", "winconv.l4", "winconv.l5", "winconv.l6"] {
        eprintln!("  • {}", t(k));
    }
    eprintln!();
}

/// « Avertissement : » dans la langue du terminal.
fn warn_label() -> &'static str {
    let l = help_lang();
    if l.starts_with("fr") {
        "Avertissement :"
    } else if l.starts_with("tr") {
        "Uyarı:"
    } else if l.starts_with("ar") {
        "تنبيه:"
    } else if l.starts_with("it") {
        "Avviso:"
    } else if l.starts_with("pt") {
        "Aviso:"
    } else if l.starts_with("es") {
        "Aviso:"
    } else {
        "Warning:"
    }
}

/// Texte d'un avertissement ou d'une erreur arrivés sous forme de clé (« warn.libs: 3 »,
/// « err.folder_empty »), dans la langue du terminal ; sinon le message tel quel.
fn say(msg: &str) -> String {
    let msg = msg.trim();
    let (key, value) = match msg.find(':') {
        Some(i) => (msg[..i].trim(), Some(msg[i + 1..].trim())),
        None => (msg, None),
    };
    if !(key.starts_with("warn.") || key.starts_with("err.")) || key.contains(' ') {
        return msg.to_string();
    }
    match crate::messages::text(key, &help_lang()) {
        Some(t) => match value.filter(|v| !v.is_empty()) {
            Some(v) if t.contains("{n}") => t.replace("{n}", v),
            Some(v) => format!("{t} ({v})"),
            None => t.to_string(),
        },
        None => msg.to_string(),
    }
}

/// Texte lisible pour les erreurs du mode texte qui arrivent sous forme de clé (« err.… »).
fn explain(msg: &str) -> String {
    let said = say(msg);
    if said != msg.trim() {
        return said;
    }
    let (key, rest) = msg.split_once(" : ").map(|(k, r)| (k, format!(" ({r})"))).unwrap_or((msg, String::new()));
    let text = match key.trim() {
        "err.update_network" => "impossible de joindre GitHub / cannot reach GitHub",
        "err.update_checksum" => "fichier téléchargé abîmé (empreinte SHA-256 différente) / downloaded file is damaged (SHA-256 mismatch)",
        "err.update_not_writable" => "pas le droit de remplacer ce fichier / not allowed to replace this file",
        "err.update_failed" => "l'installation de la nouvelle version a échoué / installing the new version failed",
        "err.update_no_asset" => "aucun fichier publié pour cette installation / no published file for this installation",
        "err.install_cancelled" => "installation annulée / installation cancelled",
        "err.no_pkexec" => "pkexec est introuvable / pkexec not found",
        "err.capture_empty" => "l'installation n'a posé aucun nouveau fichier / the installation added no new file",
        "err.capture_overlay" => "impossible de préparer la copie du système (overlayfs) / could not prepare the system copy (overlayfs)",
        "err.capture_failed" => "la commande d'installation a échoué / the install command failed",
        "err.capture_build" => "la préparation (compilation) a échoué / the build failed",
        "err.capture_no_command" => "aucune commande d'installation / no install command (--run)",
        "err.capture_source" => "choisissez un dossier de code source ou un script .sh / choose a source folder or a .sh script",
        "err.folder_empty" => "ce dossier est vide / this folder is empty",
        "err.folder_dest" => "emplacement d'installation impossible / invalid install location",
        "err.multi_none" => "aucun paquet trouvé / no package found",
        "err.install_not_here" => "ce système ne sait pas installer ce format / this system cannot install this format",
        "err.installed_unknown" => "ce logiciel n'est pas installé (voir « tamga installed ») / this software is not installed (see “tamga installed”)",
        "err.installed_no_manager" => "aucun gestionnaire de paquets reconnu (dpkg, rpm, pacman) / no known package manager",
        _ => return msg.to_string(),
    };
    format!("{text}{rest}")
}

/* ------------------------------------------------------------------ tamga suivre */

/// Garantie d'un téléchargement, en clair.
fn guarantee_text(g: &crate::follow::Guarantee) -> String {
    use crate::follow::Guarantee::*;
    match g {
        Signed { fingerprint, signer } if !signer.is_empty() => format!("signé par / signed by {signer} (clé / key {fingerprint})"),
        Signed { fingerprint, .. } => format!("signé par l'éditeur / signed by the publisher (clé / key {fingerprint})"),
        Checksum => "empreinte publiée par l'éditeur, vérifiée / publisher's checksum, verified".into(),
        Https => "HTTPS seulement, ni signature ni empreinte / HTTPS only, no signature or checksum".into(),
    }
}

/// Lit une clé : fichier, ou adresse https://.
fn read_key(net: &crate::follow::Net, k: &str) -> Result<Vec<u8>> {
    if k.starts_with("https://") {
        net.get(k)
    } else if k.starts_with("http://") {
        bail!("err.follow_not_https")
    } else {
        Ok(std::fs::read(k).with_context(|| k.to_string())?)
    }
}

fn ask_yes(question: &str, yes: bool) -> Result<bool> {
    if yes || !std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        return Ok(yes);
    }
    eprint!("{question} [O/n] ");
    let mut l = String::new();
    std::io::stdin().read_line(&mut l)?;
    Ok(!matches!(l.trim().to_lowercase().as_str(), "n" | "non" | "no" | "hayır" | "hayir"))
}

/// Télécharge, vérifie, convertit si besoin et installe la dernière version d'un logiciel suivi.
fn follow_install(net: &crate::follow::Net, f: &mut crate::follow::Followed, sys: &SystemInfo, elevation: crate::install::Elevation) -> Result<()> {
    if let Some(r) = &f.latest {
        eprintln!("Garantie / guarantee : {}", guarantee_text(&r.guarantee));
    }
    let progress = cli_progress();
    let tty = std::io::IsTerminal::is_terminal(&std::io::stderr());
    let say = move |k: &str, d: &str| match k {
        "follow.download" => eprintln!("Téléchargement / download : {d}"),
        "follow.progress" => {
            if tty {
                eprint!("\r  {d}   ");
            }
        }
        "follow.install" => eprintln!("\n→ {d}"),
        _ => progress(k, d),
    };
    crate::follow::install_latest(net, f, sys, elevation, &say, |l| eprintln!("{l}"))?;
    eprintln!("Installé / installed : {} {}", f.id, f.installed.clone().unwrap_or_default());
    Ok(())
}

/// tamga suivre ajouter|liste|verifier|installer|systeme|reprendre|retirer|depot …
fn follow_cmd(args: &[String]) -> Result<()> {
    use crate::follow;
    let sys = SystemInfo::detect();
    let mut pos: Vec<String> = Vec::new();
    let (mut package, mut key, mut name) = (None, None, None);
    let (mut yes, mut json, mut install_updates, mut notify) = (false, false, false, false);
    let mut code = false;
    let mut i = 0;
    while i < args.len() {
        let x = args[i].as_str();
        let mut val = || -> Result<String> {
            i += 1;
            args.get(i).cloned().with_context(|| format!("valeur manquante / missing value : {x}"))
        };
        match x {
            "--paquet" | "--package" | "-p" => package = Some(val()?),
            "--cle" | "--clé" | "--key" | "-k" => key = Some(val()?),
            "--nom" | "--name" | "-n" => name = Some(val()?),
            "--oui" | "--yes" | "-y" => yes = true,
            "--json" => json = true,
            "--installer" | "--install" => install_updates = true,
            "--code" | "--code-source" | "--source-code" => code = true,
            "--notifier" | "--notify" => notify = true,
            "--verbose" | "-v" => {
                let _ = crate::journal::enable(true, true);
            }
            o if o.starts_with('-') && o.len() > 1 => bail!("option inconnue / unknown option : {o}"),
            _ => pos.push(args[i].clone()),
        }
        i += 1;
    }
    let net = follow::Net::new();
    let mut st = follow::load();
    let mut elevation = crate::install::Elevation::Sudo;
    let action = pos.first().map(String::as_str).unwrap_or("liste");
    match action {
        "ajouter" | "add" => {
            let input = pos.get(1).context("tamga suivre ajouter <source> [--paquet NOM] [--cle FICHIER|URL] [--nom NOM]")?;
            // --code : suivre le code source du projet, fabriqué et installé à chaque nouvelle version.
            if code {
                let d = follow::detect_code(input)?;
                let id = follow::make_id(name.as_deref().unwrap_or(&d.id));
                if st.items.iter().any(|f| f.id == id) {
                    bail!("err.follow_exists: {id}");
                }
                let mut f = follow::Followed { id: id.clone(), source: d.source.clone(), key: false, installed: None, installed_mark: None, latest: None, checked: None, error: None, system: None };
                eprintln!("Source : {}", f.source.describe());
                let r = follow::latest(&net, &f, &sys)?;
                println!("{}  {}", id, r.version);
                f.latest = Some(r);
                f.checked = Some(follow::now());
                st.items.push(f);
                follow::save(&st)?;
                eprintln!("Suivi / followed : {id}");
                if !follow::scheduled() {
                    if let Ok(how) = follow::schedule(true) {
                        eprintln!("Vérification en arrière-plan / background check : {how}");
                    }
                }
                if ask_yes("Fabriquer et installer maintenant / build and install now ?", yes)? {
                    let mut f = st.items.pop().unwrap();
                    let res = follow_install(&net, &mut f, &sys, elevation);
                    st.items.push(f);
                    follow::save(&st)?;
                    res?;
                }
                return Ok(());
            }
            // TAMGA regarde l'adresse : paquets du dépôt, et clé de l'éditeur (trouvée et vérifiée).
            let p = follow::probe(input, package.as_deref(), &net, &sys)?;
            let mut d = p.detected.clone();
            if d.needs_package {
                // Le seul paquet du dépôt, ou celui dont le nom est dans l'adresse (« --paquet » pour un autre).
                let pick = if p.packages.len() == 1 { p.packages.first().cloned() } else { p.suggested.clone() };
                let Some(pkg) = pick else {
                    eprintln!("Paquets de ce dépôt / packages in this repository :");
                    for n in p.packages.iter().take(40) {
                        eprintln!("  {n}{}", if p.suggested.as_deref() == Some(n.as_str()) { "   ← proposé / suggested" } else { "" });
                    }
                    if p.packages.len() > 40 {
                        eprintln!("  … ({})", p.packages.len());
                    }
                    eprintln!("  tamga suivre ajouter <source> --paquet NOM");
                    bail!("err.follow_need_package");
                };
                eprintln!("Paquet / package : {pkg}{}", if p.packages.len() > 1 { "  (proposé / suggested ; --paquet NOM pour un autre / for another one)" } else { "" });
                d = follow::detect_source(input, Some(&pkg), &net)?;
            }
            if key.is_none() {
                if let Some(k) = &p.key {
                    let how = match k.origin.as_str() {
                        "keyserver" => "serveur de clés / keyserver",
                        "site" => "site du dépôt / repository website",
                        _ => "source",
                    };
                    eprintln!("Clé trouvée / key found ({how}) : {}", k.url);
                    key = Some(k.url.clone());
                } else if p.needs_key {
                    bail!("err.follow_need_key");
                }
            }
            let id = follow::make_id(name.as_deref().unwrap_or(&d.id));
            if st.items.iter().any(|f| f.id == id) {
                bail!("err.follow_exists: {id}");
            }
            let mut f = follow::Followed { id: id.clone(), source: d.source.clone(), key: false, installed: None, installed_mark: None, latest: None, checked: None, error: None, system: None };
            if let Some(k) = key.as_deref().or(d.key_url.as_deref()) {
                let bytes = read_key(&net, k)?;
                for ki in follow::store_key(&id, &bytes)? {
                    eprintln!("Clé de l'éditeur / publisher key : {}  {}", ki.fingerprint, ki.user);
                }
                eprintln!("  Comparez cette empreinte avec celle du site de l'éditeur / compare it with the one on the publisher's website.");
                f.key = true;
            }
            eprintln!("Source : {}", f.source.describe());
            let r = follow::latest(&net, &f, &sys)?;
            println!("{}  {}", id, if r.version.is_empty() { r.file_name.clone() } else { r.version.clone() });
            eprintln!("Dernière version / latest : {} ({})", if r.version.is_empty() { "?" } else { &r.version }, r.file_name);
            eprintln!("Garantie / guarantee : {}", guarantee_text(&r.guarantee));
            f.latest = Some(r);
            f.checked = Some(follow::now());
            st.items.push(f);
            follow::save(&st)?;
            eprintln!("Suivi / followed : {id}");
            if !follow::scheduled() {
                if let Ok(how) = follow::schedule(true) {
                    eprintln!("Vérification en arrière-plan / background check : {how}");
                }
            }
            if ask_yes("Installer maintenant / install now ?", yes)? {
                let mut f = st.items.pop().unwrap();
                let res = follow_install(&net, &mut f, &sys, elevation);
                st.items.push(f);
                follow::save(&st)?;
                res?;
            }
            Ok(())
        }
        "liste" | "list" => {
            if json {
                println!("{}", serde_json::to_string_pretty(&st)?);
                return Ok(());
            }
            if st.items.is_empty() {
                eprintln!("Aucun logiciel suivi / nothing followed. tamga suivre ajouter <source>");
            }
            for f in &st.items {
                let latest = f.latest.as_ref().map(|r| if r.version.is_empty() { r.file_name.clone() } else { r.version.clone() }).unwrap_or_else(|| "?".into());
                let sys_note = match f.system {
                    Some(crate::sysrepo::Mode::Native) => "  [système : dépôt de l'éditeur / system: publisher repository]",
                    Some(crate::sysrepo::Mode::Local) => "  [système : dépôt local / system: local repository]",
                    None => "",
                };
                println!(
                    "{}  installé/installed {}  disponible/available {}{}  — {}{sys_note}",
                    f.id,
                    f.installed.clone().unwrap_or_else(|| "—".into()),
                    latest,
                    if f.update_available() && f.system.is_none() { "  ⬆" } else { "" },
                    f.source.describe()
                );
            }
            Ok(())
        }
        "verifier" | "vérifier" | "check" => {
            let mut updates = Vec::new();
            // Les logiciels confiés au système sont mis à jour par lui.
            for f in st.items.iter_mut().filter(|f| f.system.is_none() && (pos.len() < 2 || pos[1..].contains(&f.id))) {
                let up = follow::check(&net, f, &sys);
                match (&f.error, up) {
                    (Some(e), _) => eprintln!("{} : {}", f.id, say(e)),
                    (None, true) => {
                        let v = f.latest.as_ref().map(|r| if r.version.is_empty() { r.file_name.clone() } else { r.version.clone() }).unwrap_or_default();
                        println!("{}  {} → {}", f.id, f.installed.clone().unwrap_or_else(|| "—".into()), v);
                        updates.push(f.id.clone());
                    }
                    (None, false) => eprintln!("{} : à jour / up to date ({})", f.id, f.installed.clone().unwrap_or_default()),
                }
            }
            follow::save(&st)?;
            if json {
                println!("{}", serde_json::to_string(&updates)?);
            }
            // En arrière-plan : les AppImage aussi (notification seulement ; la mise à jour se fait dans
            // TAMGA → Mes AppImage, ou avec « tamga appimages maj »).
            if notify && pos.len() < 2 {
                let ast = crate::appimageupdate::load_settings();
                let news: Vec<String> = crate::appimageupdate::list(&ast)
                    .iter()
                    .filter(|a| a.source.is_some())
                    .filter_map(|a| {
                        let c = crate::appimageupdate::check(&net, a, &sys);
                        (c.status == "available").then(|| format!("{} {} → {}", a.name, a.version, c.version.unwrap_or_default()))
                    })
                    .collect();
                if !news.is_empty() {
                    let fr = help_lang().starts_with("fr");
                    let title = if fr { "TAMGA : nouvelles versions de vos AppImage" } else { "TAMGA: new versions of your AppImages" };
                    let tail = if fr { "Ouvrez TAMGA → Mettre à jour mes AppImage." } else { "Open TAMGA → Update my AppImages." };
                    follow::notify(title, &format!("{}\n{tail}", news.join("\n")));
                }
            }
            // En arrière-plan (minuteur) : notification, et installation si l'utilisateur l'a choisie.
            if notify && !updates.is_empty() {
                let lines: Vec<String> = st
                    .items
                    .iter()
                    .filter(|f| updates.contains(&f.id))
                    .map(|f| format!("{} {} → {}", f.id, f.installed.clone().unwrap_or_else(|| "—".into()), f.latest.as_ref().map(|r| r.version.clone()).unwrap_or_default()))
                    .collect();
                let fr = help_lang().starts_with("fr");
                let title = if fr { "TAMGA : nouvelles versions" } else { "TAMGA: new versions" };
                let tail = match (st.auto_install, fr) {
                    (true, true) => "Installation en cours (mot de passe administrateur demandé).",
                    (true, false) => "Installing (administrator password requested).",
                    (false, true) => "Ouvrez TAMGA → Logiciels suivis pour les installer.",
                    (false, false) => "Open TAMGA → Followed software to install them.",
                };
                follow::notify(title, &format!("{}\n{tail}", lines.join("\n")));
                if st.auto_install {
                    install_updates = true;
                    elevation = crate::install::Elevation::Pkexec;
                }
            }
            if install_updates {
                for id in updates {
                    if let Some(f) = st.items.iter_mut().find(|f| f.id == id) {
                        if let Err(e) = follow_install(&net, f, &sys, elevation) {
                            eprintln!("{} : {}", id, explain(&format!("{e:#}")));
                        }
                    }
                    follow::save(&st)?;
                }
            }
            Ok(())
        }
        "installer" | "install" | "mettre-a-jour" | "update" => {
            let id = pos.get(1).context("tamga suivre installer <nom>")?;
            let Some(f) = st.items.iter_mut().find(|f| &f.id == id) else { bail!("err.follow_unknown: {id}") };
            if f.system.is_some() {
                bail!("err.sys_managed: {id}");
            }
            follow::check(&net, f, &sys);
            if let Some(e) = &f.error {
                bail!("{e}");
            }
            if !f.update_available() && f.installed.is_some() && !yes {
                eprintln!("{} : à jour / up to date ({})", f.id, f.installed.clone().unwrap_or_default());
                return Ok(());
            }
            let res = follow_install(&net, f, &sys, elevation);
            follow::save(&st)?;
            res
        }
        "retirer" | "remove" => {
            let id = pos.get(1).context("tamga suivre retirer <nom>")?;
            // Confié au système : TAMGA enlève d'abord ce qu'il y avait ajouté.
            if st.items.iter().any(|f| &f.id == id && f.system.is_some()) {
                crate::sysrepo::take_back(id, elevation, |l| eprintln!("{l}"))?;
            }
            let n = st.items.len();
            st.items.retain(|f| &f.id != id);
            if st.items.len() == n {
                bail!("err.follow_unknown: {id}");
            }
            let _ = std::fs::remove_file(follow::dir().join("cles").join(format!("{id}.key")));
            follow::save(&st)?;
            if st.items.is_empty() {
                let _ = follow::schedule(false);
            }
            eprintln!("Plus suivi / no longer followed : {id} (le logiciel reste installé / the software stays installed)");
            Ok(())
        }
        "systeme" | "système" | "system" => {
            let Some(id) = pos.get(1) else {
                // Sans nom : ce qui est confié au système.
                let s = crate::sysrepo::status(&sys);
                if json {
                    println!("{}", serde_json::to_string_pretty(&s)?);
                    return Ok(());
                }
                eprintln!("Gestionnaire de paquets / package manager : {}", s.manager.map(|m| m.name()).unwrap_or("—"));
                if s.entries.is_empty() {
                    eprintln!("Aucun logiciel confié au système / nothing handed over to the system. tamga suivre systeme <nom>");
                }
                for e in &s.entries {
                    let depot = s.depot.as_ref().and_then(|d| d.items.iter().find(|it| it.id == e.id));
                    let detail = match (e.mode, depot) {
                        (crate::sysrepo::Mode::Native, _) => match &e.existing {
                            Some(p) => format!("dépôt de l'éditeur, déjà déclaré / publisher repository, already declared ({p})"),
                            None => "dépôt de l'éditeur / publisher repository".to_string(),
                        },
                        (crate::sysrepo::Mode::Local, Some(it)) => match &it.error {
                            Some(err) => format!("dépôt local / local repository : {}", explain(err)),
                            None => format!("dépôt local / local repository : {}", it.version.clone().unwrap_or_else(|| "…".into())),
                        },
                        (crate::sysrepo::Mode::Local, None) => "dépôt local, en préparation / local repository, being prepared".to_string(),
                    };
                    println!("{}  {}", e.id, detail);
                }
                return Ok(());
            };
            let Some(f) = st.items.iter_mut().find(|f| &f.id == id) else { bail!("err.follow_unknown: {id}") };
            if f.system.is_some() {
                eprintln!("{id} : déjà confié au système / already handed over to the system");
                return Ok(());
            }
            let mode = crate::sysrepo::handover(&net, f, &sys, elevation, |l| eprintln!("{l}"))?;
            f.system = Some(mode);
            follow::save(&st)?;
            match mode {
                crate::sysrepo::Mode::Native => eprintln!("{id} : confié au système (dépôt de l'éditeur) / handed over to the system (publisher repository)"),
                crate::sysrepo::Mode::Local => {
                    eprintln!("{id} : confié au système (dépôt local de TAMGA) / handed over to the system (TAMGA local repository)");
                    if let Some(it) = crate::sysrepo::depot_state().and_then(|d| d.items.into_iter().find(|it| &it.id == id)) {
                        match (&it.error, &it.version) {
                            (Some(e), _) => eprintln!("  {}", explain(e)),
                            (None, Some(v)) => eprintln!("  dans le dépôt / in the repository : {v}"),
                            _ => {}
                        }
                    }
                }
            }
            eprintln!("Ses mises à jour arrivent maintenant avec celles du système / its updates now come with the system's.");
            Ok(())
        }
        "reprendre" | "take-back" | "takeback" => {
            let id = pos.get(1).context("tamga suivre reprendre <nom>")?;
            let Some(f) = st.items.iter_mut().find(|f| &f.id == id) else { bail!("err.follow_unknown: {id}") };
            crate::sysrepo::take_back(id, elevation, |l| eprintln!("{l}"))?;
            f.system = None;
            follow::save(&st)?;
            eprintln!("{id} : repris par TAMGA / taken back by TAMGA (le logiciel reste installé / the software stays installed)");
            Ok(())
        }
        // Lancé par le service tamga-depot (utilisateur tamga-depot) : remplit le dépôt local.
        "depot" | "dépôt" => {
            let st = crate::sysrepo::refresh(&net, &sys, &|l| println!("{l}"))?;
            let errors = st.items.iter().filter(|it| it.error.is_some()).count();
            println!("Dépôt local / local repository : {} logiciel(s), {} erreur(s)", st.items.len(), errors);
            Ok(())
        }
        a => bail!("action inconnue / unknown action : {a} (ajouter, liste, verifier, installer, systeme, reprendre, retirer)"),
    }
}

/// tamga appimages [liste|verifier|maj [FICHIER…]|ancienne FICHIER|corbeille FICHIER|source FICHIER ADRESSE|dossier CHEMIN]
/// « tamga disque iso <dossier> [--nom NOM] [--out FICHIER.iso] [--oui] ».
/// Ce qu'est une image pour une clé USB, en une ligne.
fn usb_kind_text(i: &crate::usb::Image) -> String {
    let what = match i.kind {
        "boot" => "démarre un ordinateur depuis une clé USB / starts a computer from a USB stick",
        "windows" => "installation de Windows : fichiers copiés sur la clé (FAT32, ordinateurs UEFI) / Windows installation: files copied to the stick (FAT32, UEFI computers)",
        "efi" => "démarre les ordinateurs UEFI : fichiers copiés sur la clé (FAT32) / starts UEFI computers: files copied to the stick (FAT32)",
        _ => "image de disque qui ne démarre pas depuis une clé / disc image that does not start from a stick",
    };
    let label = if i.label.is_empty() { String::new() } else { format!(" « {} »", i.label) };
    format!("{}{label} — {} — {what}", i.name, crate::journal::size(i.bytes))
}

fn usb_stick_text(s: &crate::usb::Stick) -> String {
    let vols = if s.volumes.is_empty() { String::new() } else { format!(" — contient / holds : {}", s.volumes.join(", ")) };
    format!("{}  {}  {}{vols}", s.id, s.name, crate::journal::size(s.size))
}

fn usb_cmd(args: &[String]) -> Result<()> {
    let mut pos: Vec<String> = Vec::new();
    let (mut stick, mut erase, mut yes) = (None::<String>, false, false);
    let mut it = args.iter();
    while let Some(x) = it.next() {
        match x.as_str() {
            "--cle" | "--clé" | "--stick" | "--usb" => stick = Some(it.next().cloned().ok_or_else(|| anyhow::anyhow!("{x} : clé manquante / missing stick"))?),
            "--effacer" | "--erase" => erase = true,
            "--oui" | "--yes" | "-y" => yes = true,
            "--verbose" | "-v" => {
                let _ = crate::journal::enable(true, true);
            }
            o if o.starts_with('-') && o.len() > 1 => bail!("option inconnue / unknown option : {o}"),
            _ => pos.push(x.clone()),
        }
    }
    let action = pos.first().map(String::as_str).unwrap_or("");
    match action {
        "liste" | "list" | "cles" | "clés" | "sticks" => {
            let list = crate::usb::sticks();
            if list.is_empty() {
                eprintln!("{}", say("err.usb_no_stick"));
                return Ok(());
            }
            for s in &list {
                println!("{}", usb_stick_text(s));
                if s.big {
                    eprintln!("    {}", say("warn.usb_big"));
                }
            }
            Ok(())
        }
        "image" | "info" => {
            let Some(img) = pos.get(1).map(PathBuf::from) else { bail!("tamga cle image <image>") };
            let i = crate::usb::image_info(&img)?;
            println!("{}", usb_kind_text(&i));
            if let Some(p) = crate::usb::problem(None, &i) {
                println!("{}", say(p));
            }
            Ok(())
        }
        "ecrire" | "écrire" | "write" | "mettre" => {
            let Some(img) = pos.get(1).map(PathBuf::from) else { bail!("tamga cle ecrire <image> [--cle ID] --effacer") };
            let i = crate::usb::image_info(&img)?;
            eprintln!("{}", usb_kind_text(&i));
            if let Some(p) = crate::usb::problem(None, &i) {
                bail!("{p}");
            }
            let list = crate::usb::sticks();
            let s = match &stick {
                Some(id) => list.iter().find(|s| &s.id == id).ok_or_else(|| anyhow::anyhow!("err.usb_changed"))?,
                None => match list.as_slice() {
                    [] => bail!("err.usb_no_stick"),
                    [one] => one,
                    _ => {
                        for s in &list {
                            eprintln!("  {}", usb_stick_text(s));
                        }
                        bail!("err.usb_choose");
                    }
                },
            };
            eprintln!("Clé / stick : {}", usb_stick_text(s));
            if s.big {
                eprintln!("{}", say("warn.usb_big"));
            }
            if let Some(p) = crate::usb::problem(Some(s), &i) {
                bail!("{p}");
            }
            if !erase {
                bail!("err.usb_erase_cli");
            }
            // Linux, clé d'installation (fichiers copiés) : FAT32 et découpe de install.wim.
            let missing = crate::usb::tools_missing(&i);
            if !missing.is_empty() {
                eprintln!("{}", say("err.usb_need_tools"));
                if !ask_yes(&format!("Installer / install {} ?", missing.join(", ")), yes)? {
                    bail!("err.usb_need_tools: {}", missing.join(", "));
                }
                crate::usb::install_tools(&i, &SystemInfo::detect(), crate::install::Elevation::Sudo, |l| eprintln!("{l}"))?;
            }
            let last = std::sync::Mutex::new((String::new(), 0u32));
            crate::usb::write(&s.id, &img, crate::install::Elevation::Sudo, &|stage, p| {
                let mut l = last.lock().unwrap();
                if l.0 != stage || p >= l.1 + 10 || p == 100 {
                    *l = (stage.to_string(), p);
                    let what = match stage {
                        "prepare" => "préparation de la clé / preparing the stick",
                        "verify" => "vérification / checking",
                        _ => "écriture / writing",
                    };
                    eprintln!("  {what} {p} %");
                }
            })?;
            eprintln!("{}", say("warn.usb_done"));
            Ok(())
        }
        _ => {
            print!("{}", crate::clihelp::help("cle", &help_lang()).unwrap_or_else(|| USAGE.to_string()));
            if action.is_empty() {
                Ok(())
            } else {
                bail!("action inconnue / unknown action : {action}")
            }
        }
    }
}

/// Avancement d'une gravure dans le terminal : une ligne tous les 10 %, avec le tampon et la vitesse.
struct BurnPrinter {
    last: std::sync::Mutex<(String, u32)>,
    live: std::sync::Mutex<String>,
    test: bool,
}

impl BurnPrinter {
    fn new(test: bool) -> Self {
        BurnPrinter { last: std::sync::Mutex::new((String::new(), 0)), live: std::sync::Mutex::new(String::new()), test }
    }
    fn show(&self, stage: &str, p: u32) {
        if let Some(rest) = stage.strip_prefix("live ") {
            let v: Vec<&str> = rest.split_whitespace().collect();
            let mut t = Vec::new();
            if let (Some(f), Some(b)) = (v.first(), v.get(1)) {
                let b = if *b == "-" { String::new() } else { format!(" / {b} %") };
                t.push(format!("tampon / buffer {f} %{b}"));
            }
            if let Some(x) = v.get(2).filter(|x| **x != "-") {
                t.push(format!("{x}x"));
            }
            *self.live.lock().unwrap() = t.join(", ");
            return;
        }
        if stage == "reload" {
            eprintln!("  Remettez le disque dans le graveur pour qu'il soit vérifié / put the disc back in the burner so it can be checked");
            return;
        }
        let mut l = self.last.lock().unwrap();
        if l.0 != stage || p >= l.1 + 10 || p == 100 {
            *l = (stage.to_string(), p);
            let what = match stage {
                "prepare" => "préparation de l'image / preparing the image",
                "convert" => "conversion des vidéos / converting the videos",
                "erase" => "effacement / erasing",
                "close" => "fermeture du disque / closing the disc",
                "verify" => "vérification / checking",
                _ if self.test => "essai, laser éteint / test, laser off",
                _ => "gravure / burning",
            };
            let live = self.live.lock().unwrap();
            let extra = if live.is_empty() || stage == "verify" || stage == "close" { String::new() } else { format!(" — {live}") };
            eprintln!("  {what} {p} %{extra}");
        }
    }
}

/// « 16 », « 16x » (fois), « 4234k » (ko/s), « max » → ko/s (rien : la plus rapide).
fn parse_speed(text: &str, family: &str) -> Result<Option<u32>> {
    let t = text.trim().to_lowercase();
    if matches!(t.as_str(), "" | "max" | "auto" | "0" | "la-plus-rapide" | "fastest") {
        return Ok(None);
    }
    if let Some(k) = t.strip_suffix('k') {
        return k.trim().parse::<u32>().map(Some).map_err(|_| anyhow::anyhow!("--vitesse : {text} ?"));
    }
    let x: f32 = t.trim_end_matches('x').replace(',', ".").parse().map_err(|_| anyhow::anyhow!("--vitesse / --speed : « {text} » ? (16, 16x, 4234k, max)"))?;
    Ok(Some((x * crate::disc::one_x(family)).round().max(1.0) as u32))
}

/// Plusieurs disques : attend qu'un disque vierge soit mis (Ctrl+C pour arrêter).
fn wait_next_disc(drive: &str, n: u32, total: u32, ok: &dyn Fn(Option<&crate::disc::Media>) -> bool) {
    eprintln!();
    eprintln!("Disque {} sur {total} gravé. Mettez un disque vierge : TAMGA continue tout seul (Ctrl+C pour arrêter).", n - 1);
    eprintln!("Disc {} of {total} burned. Put in a blank disc: TAMGA goes on by itself (Ctrl+C to stop).", n - 1);
    loop {
        std::thread::sleep(std::time::Duration::from_secs(3));
        if let Ok(m) = crate::disc::probe(drive) {
            if m.as_ref().is_some_and(|m| m.blank) && ok(m.as_ref()) {
                eprintln!("Disque {n} sur {total} / disc {n} of {total}");
                return;
            }
        }
    }
}

fn disc_cmd(args: &[String]) -> Result<()> {
    let mut pos: Vec<String> = Vec::new();
    let (mut speed, mut test, mut test_only, mut verify, mut copies) = (None::<String>, false, false, false, 1u32);
    let (mut pause, mut cd_title, mut cd_artist, mut no_cdtext, mut list_only) = (2u32, None::<String>, None::<String>, false, false);
    let (mut ntsc, mut normal_quality, mut chapters, mut iso_out, mut image_out, mut folder_out) = (false, false, 5u32, None::<PathBuf>, None::<PathBuf>, None::<PathBuf>);
    let mut subs_on = false;
    let (mut label, mut out, mut yes, mut drive, mut erase, mut full) = (None::<String>, None::<PathBuf>, false, None::<String>, false, false);
    let (mut append, mut close) = (false, true);
    let mut password: Option<String> = None;
    let mut it = args.iter();
    while let Some(x) = it.next() {
        match x.as_str() {
            "--nom" | "--name" => label = Some(it.next().cloned().ok_or_else(|| anyhow::anyhow!("{x} : nom manquant / missing name"))?),
            "--out" | "-o" => out = Some(PathBuf::from(it.next().ok_or_else(|| anyhow::anyhow!("{x} : fichier manquant / missing file"))?)),
            "--oui" | "--yes" | "-y" => yes = true,
            "--graveur" | "--lecteur" | "--drive" => drive = Some(it.next().cloned().ok_or_else(|| anyhow::anyhow!("{x} : graveur manquant / missing drive"))?),
            "--effacer" | "--erase" => erase = true,
            "--complet" | "--full" => full = true,
            "--ajouter" | "--add" => append = true,
            "--ne-pas-cloturer" | "--ne-pas-clôturer" | "--no-close" | "--laisser-ouvert" | "--leave-open" => close = false,
            "--mot-de-passe" | "--password" => password = Some(it.next().cloned().ok_or_else(|| anyhow::anyhow!("{x} : mot de passe manquant / missing password"))?),
            "--vitesse" | "--speed" => speed = Some(it.next().cloned().ok_or_else(|| anyhow::anyhow!("{x} : vitesse manquante / missing speed (16, 16x, max)"))?),
            "--essai" | "--test" => test = true,
            "--essai-seul" | "--test-only" | "--simulation" | "--simulate" => test_only = true,
            "--verifier" | "--vérifier" | "--verify" => verify = true,
            "--pause" => {
                pause = it.next().and_then(|n| n.trim_end_matches('s').parse::<u32>().ok()).filter(|n| *n <= crate::audiocd::MAX_PAUSE).ok_or_else(|| anyhow::anyhow!("{x} : secondes de 0 à 10 / seconds from 0 to 10"))?;
            }
            "--titre" | "--title" => cd_title = Some(it.next().cloned().ok_or_else(|| anyhow::anyhow!("{x} : titre manquant / missing title"))?),
            "--artiste" | "--artist" => cd_artist = Some(it.next().cloned().ok_or_else(|| anyhow::anyhow!("{x} : artiste manquant / missing artist"))?),
            "--sans-titres" | "--no-cd-text" | "--no-cdtext" => no_cdtext = true,
            "--liste" | "--list" => list_only = true,
            "--ntsc" => ntsc = true,
            "--pal" => ntsc = false,
            "--qualite-normale" | "--qualité-normale" | "--normal-quality" => normal_quality = true,
            "--chapitres" | "--chapters" => {
                chapters = it.next().and_then(|n| n.parse::<u32>().ok()).filter(|n| *n <= 60).ok_or_else(|| anyhow::anyhow!("{x} : minutes de 0 à 60 / minutes from 0 to 60"))?;
            }
            "--iso" => iso_out = Some(PathBuf::from(it.next().ok_or_else(|| anyhow::anyhow!("{x} : fichier .iso manquant / missing .iso file"))?)),
            "--image" => image_out = Some(PathBuf::from(it.next().ok_or_else(|| anyhow::anyhow!("{x} : fichier .cue manquant / missing .cue file"))?)),
            "--sous-titres-affiches" | "--subtitles-on" => subs_on = true,
            "--dossier" | "--folder" => folder_out = Some(PathBuf::from(it.next().ok_or_else(|| anyhow::anyhow!("{x} : dossier manquant / missing folder"))?)),
            "--copies" => {
                copies = it.next().and_then(|n| n.parse::<u32>().ok()).filter(|n| (1..=99).contains(n)).ok_or_else(|| anyhow::anyhow!("{x} : nombre de 1 à 99 / number from 1 to 99"))?;
            }
            "--verbose" | "-v" => {
                let _ = crate::journal::enable(true, true);
            }
            o if o.starts_with('-') && o.len() > 1 => bail!("option inconnue / unknown option : {o}"),
            _ => pos.push(x.clone()),
        }
    }
    let action = pos.first().map(String::as_str).unwrap_or("");
    let ensure_tools_for = |yes: bool, raw: bool| -> Result<()> {
        let missing = crate::disc::tools_missing_for(raw);
        if !missing.is_empty() {
            let sys = SystemInfo::detect();
            let key = if missing.contains(&"xorriso") { "err.disc_need_xorriso" } else { "err.disc_need_cdrdao" };
            eprintln!("{}", say(key));
            if !ask_yes(&format!("Installer / install {} ?", missing.join(", ")), yes)? {
                bail!("{key}");
            }
            crate::disc::install_tools_for(&sys, crate::install::Elevation::Sudo, raw, |l| eprintln!("{l}"))?;
        }
        Ok(())
    };
    let ensure_tools = |yes: bool| ensure_tools_for(yes, false);
    // « Image Nero : 1 piste de données et 12 pistes de musique (47 min) ».
    let describe = |i: &crate::discimg::Info| {
        let kind = match i.format.as_str() {
            "iso" => "Image ISO",
            "cue" => "Image CUE/BIN",
            "nrg" => "Image Nero / Nero image",
            "ccd" => "Image CloneCD / CloneCD image",
            "mds" => "Image Alcohol 120 % / Alcohol 120% image",
            "cdi" => "Image DiscJuggler / DiscJuggler image",
            "chd" => "Image CHD (MAME) / CHD image (MAME)",
            "isz" => "Image UltraISO compressée / compressed UltraISO image",
            "ecm" => "Image ECM / ECM image",
            "mdx" => "Image DAEMON Tools / DAEMON Tools image",
            "daa" => "Image PowerISO / PowerISO image",
            "gbi" => "Image gBurner / gBurner image",
            "uif" => "Image MagicISO / MagicISO image",
            "c2d" => "Image Roxio / Roxio image",
            "cif" => "Image Easy CD Creator / Easy CD Creator image",
            "b6t" => "Image BlindWrite / BlindWrite image",
            "cso" => "Image CSO (PSP) / CSO image (PSP)",
            "packed" => "Image compressée (.gz, .xz) / compressed image (.gz, .xz)",
            "toc" => "Image cdrdao (TOC) / cdrdao image (TOC)",
            _ => "Image de disque / disc image",
        };
        let mut parts = Vec::new();
        if i.data > 0 {
            parts.push(format!("{} piste(s) de données / data track(s)", i.data));
        }
        if i.audio > 0 {
            parts.push(format!("{} piste(s) de musique / audio track(s), {} min {:02} s", i.audio, i.seconds / 60, i.seconds % 60));
        }
        let label = if i.label.is_empty() { String::new() } else { format!(" « {} »", i.label) };
        format!("{kind}{label} : {} — {}", parts.join(", "), crate::journal::size(i.bytes))
    };
    let media_text = |m: &Option<crate::disc::Media>| match m {
        None => "pas de disque / no disc".to_string(),
        Some(m) => format!(
            "{} — {}{}",
            m.kind,
            if m.blank {
                "vierge / blank"
            } else if m.appendable && !m.erasable {
                "resté ouvert, on peut y ajouter (--ajouter) / left open, files can be added (--add)"
            } else if m.writable {
                "réinscriptible, contient des fichiers / rewritable, holds files"
            } else if m.closed {
                "déjà gravé et clôturé / already burned and closed"
            } else {
                "ne peut pas être gravé / cannot be burned"
            },
            m.free.filter(|_| m.blank || (m.appendable && !m.erasable)).map(|f| format!(" — {} libres / free", crate::journal::size(f))).unwrap_or_default()
        ),
    };
    // Options de gravure (vitesse choisie d'après le disque mis).
    let options = |media: &Option<crate::disc::Media>, simulate: bool| -> Result<crate::disc::BurnOptions> {
        let family = media.as_ref().map(|m| m.family.clone()).unwrap_or_else(|| "cd".into());
        Ok(crate::disc::BurnOptions { speed: speed.as_deref().map(|v| parse_speed(v, &family)).transpose()?.flatten(), simulate, verify: verify && !simulate })
    };
    let tell_options = |o: &crate::disc::BurnOptions, media: &Option<crate::disc::Media>| {
        let family = media.as_ref().map(|m| m.family.as_str()).unwrap_or("cd");
        let sp = o.speed.map(|k| format!("{:.1}x ({k} ko/s)", k as f32 / crate::disc::one_x(family))).unwrap_or_else(|| "la plus rapide / fastest".into());
        eprintln!("Vitesse / speed : {sp}{}", if verify { " — vérifié après / checked afterwards" } else { "" });
    };
    if (test || test_only) && cfg!(windows) {
        bail!("err.disc_sim_windows");
    }
    match action {
        "vitesses" | "speeds" => {
            let drive = match drive {
                Some(d) => d,
                None => crate::disc::drives().into_iter().find(|d| d.burner).map(|d| d.id).ok_or_else(|| anyhow::anyhow!("err.disc_no_drive"))?,
            };
            let media = crate::disc::probe(&drive)?;
            eprintln!("Graveur / burner : {drive} — {}", media_text(&media));
            let list = crate::disc::speeds(&drive)?;
            if list.is_empty() {
                eprintln!("Le graveur ne donne pas ses vitesses : TAMGA grave à la plus rapide / the burner does not list its speeds: TAMGA burns at the fastest.");
            }
            for v in list.iter().rev() {
                println!("{:.1}x\t{} ko/s / kB/s", v.x, v.kbps);
            }
            match crate::disc::simulate_problem(media.as_ref()) {
                None => eprintln!("Essai possible (--essai) / test possible (--test)"),
                Some(k) => eprintln!("{}", say(k)),
            }
            Ok(())
        }
        "cd-audio" | "audio-cd" | "musique" | "music" => {
            let paths: Vec<PathBuf> = pos[1..].iter().map(PathBuf::from).collect();
            if paths.is_empty() {
                bail!("tamga disque cd-audio <morceaux ou dossiers…> [--pause N] [--titre T] [--artiste A] [--graveur ID] [--liste] [--oui]");
            }
            let missing = crate::audiocd::tools_missing();
            if !missing.is_empty() {
                eprintln!("{}", say("err.audio_need_ffmpeg").split(',').next().unwrap_or_default());
                if !ask_yes(&format!("Installer / install {} ?", missing.join(", ")), yes)? {
                    bail!("err.audio_need_ffmpeg");
                }
                crate::audiocd::install_tools(&SystemInfo::detect(), crate::install::Elevation::Sudo, |l| eprintln!("{l}"))?;
            }
            let mut songs = Vec::new();
            for f in crate::audiocd::expand(&paths) {
                match crate::audiocd::song(&f) {
                    Ok(s) => songs.push(s),
                    Err(e) => eprintln!("  ✗ {} — {}", f.display(), say(e.to_string().split(':').next().unwrap_or_default())),
                }
            }
            if songs.is_empty() {
                bail!("err.audio_nothing");
            }
            if songs.len() > crate::audiocd::MAX_TRACKS {
                bail!("err.audio_too_many");
            }
            let mmss = |sectors: u64| format!("{}:{:02}", sectors / 75 / 60, sectors / 75 % 60);
            for (i, s) in songs.iter().enumerate() {
                let title = if s.title.is_empty() { s.name.clone() } else { s.title.clone() };
                let artist = if s.artist.is_empty() { String::new() } else { format!(" — {}", s.artist) };
                println!("{:2}. {title}{artist}  {}", i + 1, mmss((s.seconds * 75.0).ceil() as u64));
            }
            let secs: Vec<f64> = songs.iter().map(|s| s.seconds).collect();
            let sectors = crate::audiocd::total_sectors(&secs, pause);
            eprintln!("Total : {} (pause {pause} s) — CD de 80 min : {}", mmss(sectors), if sectors <= 360_000 { "ça tient / fits".to_string() } else { format!("{} de trop / too much", mmss(sectors - 360_000)) });
            if list_only {
                return Ok(());
            }
            let drive = match drive {
                Some(d) => d,
                None => {
                    let list = crate::disc::drives();
                    crate::disc::pick_drive(&list, sectors * 2048, None).map(|d| d.id.clone()).ok_or_else(|| anyhow::anyhow!("err.disc_no_drive"))?
                }
            };
            let media = crate::disc::probe(&drive)?;
            eprintln!("Graveur / burner : {drive} — {}", media_text(&media));
            if let Some(k) = crate::disc::raw_problem(media.as_ref(), sectors, erase) {
                if k == "err.disc_not_blank" {
                    eprintln!("{}", say(k));
                    bail!("err.disc_not_blank_cli");
                }
                bail!("{}", if k == "err.discimg_needs_cd" { "err.audio_needs_cd" } else { k });
            }
            let first = &songs[0];
            let plan = crate::audiocd::Plan {
                songs: songs.iter().map(|s| crate::audiocd::PlanSong { path: s.path.clone(), title: if s.title.is_empty() { s.name.clone() } else { s.title.clone() }, artist: s.artist.clone() }).collect(),
                pause,
                title: cd_title.clone().unwrap_or_else(|| first.album.clone()),
                artist: cd_artist.clone().unwrap_or_else(|| first.artist.clone()),
                cdtext: !no_cdtext && !cfg!(windows),
            };
            if plan.cdtext {
                eprintln!("CD-TEXT : « {} » — {}", plan.title, plan.artist);
            }
            tell_options(&options(&media, false)?, &media);
            for n in 1..=copies {
                let erase = if n > 1 {
                    wait_next_disc(&drive, n, copies, &|m| crate::disc::raw_problem(m, sectors, false).is_none());
                    false
                } else {
                    erase
                };
                if test || test_only {
                    let pr = BurnPrinter::new(true);
                    crate::disc::with_options(options(&media, true)?, || crate::audiocd::burn(&drive, &plan, erase, &|s, p| pr.show(s, p)))?;
                    eprintln!("Essai réussi, rien n'a été écrit / test passed, nothing was written.");
                    if test_only {
                        return Ok(());
                    }
                }
                let pr = BurnPrinter::new(false);
                crate::disc::with_options(options(&media, false)?, || crate::audiocd::burn(&drive, &plan, erase, &|s, p| pr.show(s, p)))?;
                eprintln!("CD audio gravé, disque éjecté / audio CD burned, disc ejected.");
            }
            crate::audiocd::forget();
            Ok(())
        }
        "dvd-video" | "dvd" => {
            if cfg!(windows) {
                bail!("err.dvd_windows");
            }
            let paths: Vec<PathBuf> = pos[1..].iter().map(PathBuf::from).collect();
            if paths.is_empty() {
                bail!("tamga disque dvd-video <vidéos ou dossiers…> [--ntsc] [--qualite-normale] [--chapitres N] [--titre T] [--iso FICHIER.iso] [--graveur ID] [--liste] [--oui]");
            }
            let missing = crate::dvdvideo::tools_missing();
            if !missing.is_empty() {
                if !ask_yes(&format!("Installer / install {} ?", missing.join(", ")), yes)? {
                    bail!("err.dvd_need_tools");
                }
                crate::dvdvideo::install_tools(&SystemInfo::detect(), crate::install::Elevation::Sudo, |l| eprintln!("{l}"))?;
            }
            let mut videos = Vec::new();
            for f in crate::dvdvideo::expand(&paths) {
                match crate::dvdvideo::video(&f) {
                    Ok(v) => videos.push(v),
                    Err(e) => eprintln!("  ✗ {} — {}", f.display(), say(e.to_string().split(':').next().unwrap_or_default())),
                }
            }
            if videos.is_empty() {
                bail!("err.dvd_nothing");
            }
            let mmss = |secs: f64| format!("{}:{:02}:{:02}", secs as u64 / 3600, secs as u64 / 60 % 60, secs as u64 % 60);
            for (i, v) in videos.iter().enumerate() {
                let title = if v.title.is_empty() { v.name.clone() } else { v.title.clone() };
                let langs = |t: &[crate::dvdvideo::Track]| t.iter().map(|t| if t.lang.is_empty() { "?".to_string() } else { t.lang.clone() }).collect::<Vec<_>>().join(", ");
                let mut extra = String::new();
                if v.audios.len() > 1 {
                    extra += &format!("  son / sound : {}", langs(&v.audios));
                }
                if !v.subs.is_empty() {
                    extra += &format!("  sous-titres / subtitles : {}", langs(&v.subs));
                }
                println!("{:2}. {title}  {}×{}  {}{}{extra}", i + 1, v.width, v.height, mmss(v.seconds), if v.audio { "" } else { "  (sans son / no sound)" });
            }
            let plan = crate::dvdvideo::Plan {
                videos: videos.iter().map(|v| v.path.clone()).collect(),
                norm: if ntsc { crate::dvdvideo::Norm::Ntsc } else { crate::dvdvideo::Norm::Pal },
                fill: !normal_quality,
                chapters,
                title: cd_title.clone().unwrap_or_else(|| if videos[0].title.is_empty() { videos[0].name.clone() } else { videos[0].title.clone() }),
                // Le menu se dessine dans l'écran de TAMGA ; en ligne de commande, le DVD commence tout de suite.
                menu: None,
                // Toutes les pistes de son, et les sous-titres des vidéos ou posés à côté d'elles.
                audio_langs: Vec::new(),
                audio_map: Vec::new(),
                subs: crate::dvdvideo::auto_subs(&videos),
                sub_on: subs_on,
                sub_size: String::new(),
                sub_color: String::new(),
            };
            let n_audio = crate::dvdvideo::audio_langs(&plan, &videos).len();
            let secs: Vec<f64> = videos.iter().map(|v| v.seconds).collect();
            let dars: Vec<f64> = videos.iter().map(|v| v.dar).collect();
            let show = |enc: &crate::dvdvideo::Encoding| {
                eprintln!(
                    "{} — {}×{} {} — {} kbit/s — {:.2} Go{}",
                    if ntsc { "NTSC" } else { "PAL" },
                    enc.width,
                    enc.height,
                    if enc.wide { "16:9" } else { "4:3" },
                    enc.video_kbps,
                    enc.bytes as f64 / 1e9,
                    if enc.at_max { " (qualité la plus haute / highest quality)" } else { "" }
                );
            };
            if list_only {
                show(&crate::dvdvideo::choose_with(&secs, &dars, plan.norm, plan.fill, crate::dvdvideo::DVD5, n_audio, plan.subs.len())?);
                return Ok(());
            }
            let printer = BurnPrinter::new(false);
            let stage = |s: &str, p: u32| match s {
                "convert" => printer.show("convert", p),
                "author" | "image" => {
                    if p == 0 {
                        eprintln!("  {}", if s == "author" { "rangement en DVD vidéo / arranging the video DVD" } else { "image du disque / disc image" });
                    }
                }
                _ => printer.show(s, p),
            };
            if let Some(out) = iso_out {
                let enc = crate::dvdvideo::save_iso(&plan, crate::dvdvideo::DVD5, &out, &stage)?;
                show(&enc);
                eprintln!("Image enregistrée / image saved : {}", out.display());
                return Ok(());
            }
            let drive = match drive {
                Some(d) => d,
                None => {
                    let list = crate::disc::drives();
                    let est = crate::dvdvideo::choose(&secs, &dars, plan.norm, plan.fill, crate::dvdvideo::DVD5)?;
                    crate::disc::pick_drive(&list, est.bytes, None).map(|d| d.id.clone()).ok_or_else(|| anyhow::anyhow!("err.disc_no_drive"))?
                }
            };
            let media = crate::disc::probe(&drive)?;
            eprintln!("Graveur / burner : {drive} — {}", media_text(&media));
            tell_options(&options(&media, false)?, &media);
            for n in 1..=copies {
                let erase = if n > 1 {
                    wait_next_disc(&drive, n, copies, &|m| m.is_some_and(|m| m.family != "cd"));
                    false
                } else {
                    erase
                };
                if test || test_only {
                    let pr = BurnPrinter::new(true);
                    crate::disc::with_options(options(&media, true)?, || crate::dvdvideo::burn(&drive, &plan, erase, &|s, p| if matches!(s, "convert" | "author" | "image") { stage(s, p) } else { pr.show(s, p) }))?;
                    eprintln!("Essai réussi, rien n'a été écrit / test passed, nothing was written.");
                    if test_only {
                        return Ok(());
                    }
                }
                crate::disc::with_options(options(&media, false)?, || crate::dvdvideo::burn(&drive, &plan, erase, &stage))?;
                eprintln!("{}", if verify { "DVD gravé et vérifié, disque éjecté / DVD burned and checked, disc ejected." } else { "DVD gravé, disque éjecté / DVD burned, disc ejected." });
            }
            crate::dvdvideo::forget();
            Ok(())
        }
        "divx" | "mkv" | "hevc" | "h265" | "mp4" => {
            let kind = match action { "divx" => crate::videofile::Kind::Divx, "mkv" => crate::videofile::Kind::Mkv, "mp4" => crate::videofile::Kind::Mp4, _ => crate::videofile::Kind::Hevc };
            let paths: Vec<PathBuf> = pos[1..].iter().map(PathBuf::from).collect();
            if paths.is_empty() {
                bail!("tamga disque {action} <vidéos ou dossiers…> [--qualite-normale] [--titre T] [--dossier DOSSIER] [--liste] [--graveur ID] [--effacer] [--vitesse 16x] [--essai] [--verifier] [--copies N] [--oui]");
            }
            let burning = !list_only && folder_out.is_none();
            let missing = crate::videofile::tools_missing(kind, burning);
            if !missing.is_empty() {
                let source = missing.iter().find(|m| *m == "rpmfusion" || *m == "packman");
                let question = match source.map(String::as_str) {
                    Some("rpmfusion") => "Ajouter le dépôt RPM Fusion et installer le ffmpeg complet (H.264, HEVC) / add the RPM Fusion repository and install the complete ffmpeg ?".to_string(),
                    Some(_) => "Ajouter le dépôt Packman et installer le ffmpeg complet (H.264, HEVC) / add the Packman repository and install the complete ffmpeg ?".to_string(),
                    None => format!("Installer / install {} ?", missing.join(", ")),
                };
                let optional = missing.iter().any(|m| m == "optional");
                if ask_yes(&question, yes)? {
                    crate::videofile::install_tools(kind, burning, &SystemInfo::detect(), crate::install::Elevation::Sudo, |l| eprintln!("{l}"))?;
                } else if !optional {
                    bail!("err.vfile_need_codecs");
                } else {
                    eprintln!("H.264 avec OpenH264 (un peu moins beau) / H.264 with OpenH264 (a little less nice)");
                    if burning && !crate::disc::tools_missing().is_empty() {
                        crate::disc::install_tools(&SystemInfo::detect(), crate::install::Elevation::Sudo, |l| eprintln!("{l}"))?;
                    }
                }
            }
            let mut videos = Vec::new();
            for f in crate::dvdvideo::expand(&paths) {
                match crate::dvdvideo::video(&f) {
                    Ok(v) => videos.push(v),
                    Err(e) => eprintln!("  ✗ {} — {}", f.display(), say(e.to_string().split(':').next().unwrap_or_default())),
                }
            }
            if videos.is_empty() {
                bail!("err.dvd_nothing");
            }
            let plan = crate::videofile::Plan {
                videos: videos.iter().map(|v| v.path.clone()).collect(),
                kind,
                fill: !normal_quality,
                title: cd_title.clone().unwrap_or_else(|| if videos[0].title.is_empty() { videos[0].name.clone() } else { videos[0].title.clone() }),
            };
            // Place : le disque mis dans le graveur choisi (ou un DVD de 4,7 Go).
            let capacity_of = |id: &str| crate::disc::probe(id).ok().flatten().filter(|m| m.writable || m.blank).and_then(|m| if m.blank { m.free } else { m.capacity.or(m.free) });
            let capacity = drive.as_deref().and_then(capacity_of).unwrap_or(crate::videofile::DVD5);
            let e = crate::videofile::choose(kind, &videos, plan.fill, capacity)?;
            for (i, v) in videos.iter().enumerate() {
                let title = if v.title.is_empty() { v.name.clone() } else { v.title.clone() };
                let p = &e.pictures[i];
                println!("{:2}. {title}  {}×{} → {}×{} {} im/s, {} kbit/s  {}:{:02}:{:02}", i + 1, v.width, v.height, p.width, p.height, (p.fps * 100.0).round() / 100.0, e.video_kbps[i], v.seconds as u64 / 3600, v.seconds as u64 / 60 % 60, v.seconds as u64 % 60);
            }
            eprintln!("{} — {} Mo / MB{}", kind.name(), e.bytes / 1_000_000, if e.at_max { " — qualité la plus haute / highest quality" } else { "" });
            if list_only {
                return Ok(());
            }
            let printer = BurnPrinter::new(false);
            let stage = |s: &str, p: u32| printer.show(s, p);
            if let Some(dir) = folder_out.clone() {
                let (_, files) = crate::videofile::save(&plan, capacity, &dir, &stage)?;
                for f in &files {
                    eprintln!("  ✓ {}", f.display());
                }
                return Ok(());
            }
            let drive = match drive {
                Some(d) => d,
                None => {
                    let list = crate::disc::drives();
                    crate::disc::pick_drive(&list, e.bytes, None).map(|d| d.id.clone()).ok_or_else(|| anyhow::anyhow!("err.disc_no_drive"))?
                }
            };
            let media = crate::disc::probe(&drive)?;
            eprintln!("Graveur / burner : {drive} — {}", media_text(&media));
            tell_options(&options(&media, false)?, &media);
            for n in 1..=copies {
                let erase = if n > 1 {
                    wait_next_disc(&drive, n, copies, &|m| m.is_some());
                    false
                } else {
                    erase
                };
                if test || test_only {
                    let pr = BurnPrinter::new(true);
                    crate::disc::with_options(options(&media, true)?, || crate::videofile::burn(&drive, &plan, erase, &|s, p| if s == "convert" { stage(s, p) } else { pr.show(s, p) }))?;
                    eprintln!("Essai réussi, rien n'a été écrit / test passed, nothing was written.");
                    if test_only {
                        return Ok(());
                    }
                }
                crate::disc::with_options(options(&media, false)?, || crate::videofile::burn(&drive, &plan, erase, &stage))?;
                eprintln!("Disque gravé, éjecté / disc burned, ejected.");
            }
            crate::videofile::forget();
            Ok(())
        }
        "vcd" | "svcd" | "cvd" => {
            if cfg!(windows) {
                bail!("err.vcd_windows");
            }
            let kind = match action { "svcd" => crate::vcd::Kind::Svcd, "cvd" => crate::vcd::Kind::Cvd, _ => crate::vcd::Kind::Vcd };
            let paths: Vec<PathBuf> = pos[1..].iter().map(PathBuf::from).collect();
            if paths.is_empty() {
                bail!("tamga disque {action} <vidéos ou dossiers…> [--ntsc] [--qualite-normale] [--titre T] [--image FICHIER.cue] [--graveur ID] [--liste] [--oui]");
            }
            let missing = crate::vcd::tools_missing();
            if !missing.is_empty() {
                if !ask_yes(&format!("Installer / install {} ?", missing.join(", ")), yes)? {
                    bail!("err.vcd_need_tools");
                }
                crate::vcd::install_tools(&SystemInfo::detect(), crate::install::Elevation::Sudo, |l| eprintln!("{l}"))?;
            }
            let mut videos = Vec::new();
            for f in crate::dvdvideo::expand(&paths) {
                match crate::dvdvideo::video(&f) {
                    Ok(v) => videos.push(v),
                    Err(e) => eprintln!("  ✗ {} — {}", f.display(), say(e.to_string().split(':').next().unwrap_or_default())),
                }
            }
            if videos.is_empty() {
                bail!("err.dvd_nothing");
            }
            for (i, v) in videos.iter().enumerate() {
                let title = if v.title.is_empty() { v.name.clone() } else { v.title.clone() };
                println!("{:2}. {title}  {}×{}  {}:{:02}:{:02}", i + 1, v.width, v.height, v.seconds as u64 / 3600, v.seconds as u64 / 60 % 60, v.seconds as u64 % 60);
            }
            let plan = crate::vcd::Plan {
                videos: videos.iter().map(|v| v.path.clone()).collect(),
                kind,
                norm: if ntsc { crate::dvdvideo::Norm::Ntsc } else { crate::dvdvideo::Norm::Pal },
                fill: !normal_quality,
                title: cd_title.clone().unwrap_or_else(|| videos[0].name.clone()),
            };
            let secs: Vec<f64> = videos.iter().map(|v| v.seconds).collect();
            let show = |e: &crate::dvdvideo::Encoding| eprintln!("{} {} — {}×{} 4:3 — {} kbit/s — {} min sur un CD de 80 min / on an 80-min CD", action.to_uppercase(), if ntsc { "NTSC" } else { "PAL" }, e.width, e.height, e.video_kbps, e.bytes / 2048 / 75 / 60);
            if list_only {
                show(&crate::vcd::choose(kind, &secs, plan.norm, plan.fill, crate::vcd::CD80)?);
                return Ok(());
            }
            let printer = BurnPrinter::new(false);
            let stage = |s: &str, p: u32| match s {
                "convert" => printer.show("convert", p),
                "image" => {
                    if p == 0 {
                        eprintln!("  image du disque / disc image");
                    }
                }
                _ => printer.show(s, p),
            };
            if let Some(out) = iso_out.clone().or_else(|| image_out.clone()) {
                let mut cue = out;
                cue.set_extension("cue");
                let e = crate::vcd::make_image(&plan, crate::vcd::CD80, &cue, &stage)?;
                show(&e);
                eprintln!("Image enregistrée / image saved : {} + {}", cue.display(), cue.with_extension("bin").display());
                return Ok(());
            }
            let drive = match drive {
                Some(d) => d,
                None => {
                    let list = crate::disc::drives();
                    let e = crate::vcd::choose(kind, &secs, plan.norm, plan.fill, crate::vcd::CD80)?;
                    crate::disc::pick_drive(&list, e.bytes, None).map(|d| d.id.clone()).ok_or_else(|| anyhow::anyhow!("err.disc_no_drive"))?
                }
            };
            let media = crate::disc::probe(&drive)?;
            eprintln!("Graveur / burner : {drive} — {}", media_text(&media));
            tell_options(&options(&media, false)?, &media);
            for n in 1..=copies {
                let erase = if n > 1 {
                    wait_next_disc(&drive, n, copies, &|m| m.is_some_and(|m| m.family == "cd"));
                    false
                } else {
                    erase
                };
                if test || test_only {
                    let pr = BurnPrinter::new(true);
                    crate::disc::with_options(options(&media, true)?, || crate::vcd::burn(&drive, &plan, erase, &|s, p| if matches!(s, "convert" | "image") { stage(s, p) } else { pr.show(s, p) }))?;
                    eprintln!("Essai réussi, rien n'a été écrit / test passed, nothing was written.");
                    if test_only {
                        return Ok(());
                    }
                }
                crate::disc::with_options(options(&media, false)?, || crate::vcd::burn(&drive, &plan, erase, &stage))?;
                eprintln!("{} gravé, disque éjecté / {} burned, disc ejected.", action.to_uppercase(), action.to_uppercase());
            }
            crate::vcd::forget();
            Ok(())
        }
        "lecteurs" | "drives" | "graveurs" => {
            let list = crate::disc::drives();
            if list.is_empty() {
                eprintln!("{}", say("err.disc_no_drive"));
                return Ok(());
            }
            for d in &list {
                println!("{}  {}  {}", d.id, d.name, if d.burner { "graveur / burner" } else { "lecteur / reader" });
                eprintln!("    {}", media_text(&d.media));
            }
            Ok(())
        }
        "graver" | "burn" => {
            let items: Vec<PathBuf> = pos[1..].iter().map(PathBuf::from).collect();
            if items.is_empty() {
                bail!("tamga disque graver <fichiers ou dossiers…> [--graveur ID] [--nom NOM] [--effacer] [--oui]");
            }
            if let Some(p) = items.iter().find(|p| !p.exists()) {
                bail!("err.disc_missing_file: {}", p.display());
            }
            ensure_tools(yes)?;
            let (bytes, files) = crate::disc::items_size(&items);
            let drive = match drive {
                Some(d) => d,
                None => {
                    let list = crate::disc::drives();
                    crate::disc::pick_drive(&list, bytes, None).map(|d| d.id.clone()).ok_or_else(|| anyhow::anyhow!("err.disc_no_drive"))?
                }
            };
            let media = crate::disc::probe(&drive)?;
            eprintln!("Graveur / burner : {drive} — {}", media_text(&media));
            let way = if erase { crate::disc::Way::Erase } else if append { crate::disc::Way::Append } else { crate::disc::Way::New };
            if let Some((need, room)) = crate::disc::fill(media.as_ref(), bytes, way) {
                let over = if need > room { format!(" — {} de trop / too much", crate::journal::size(need - room)) } else { String::new() };
                eprintln!("Place / room : {} sur / of {} ({} %){over}", crate::journal::size(need), crate::journal::size(room), need * 100 / room.max(1));
            }
            if let Some(k) = crate::disc::burn_problem(media.as_ref(), bytes, way) {
                if k == "err.disc_not_blank" {
                    eprintln!("{}", say(k));
                    bail!("err.disc_not_blank_cli");
                }
                if k == "err.disc_appendable" {
                    eprintln!("{}", say(k));
                    bail!("err.disc_appendable_cli");
                }
                bail!("{k}");
            }
            let label = label.unwrap_or_else(|| crate::disc::label_for(&items[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
            eprintln!("{} fichier(s), {} → « {} »", files, crate::journal::size(bytes), crate::disc::clean_label(&label));
            eprintln!("{}", if close { "Disque clôturé à la fin / disc closed at the end" } else { "Disque laissé ouvert / disc left open" });
            tell_options(&options(&media, false)?, &media);
            for n in 1..=copies {
                let way = if n > 1 {
                    wait_next_disc(&drive, n, copies, &|m| crate::disc::burn_problem(m, bytes, crate::disc::Way::New).is_none());
                    crate::disc::Way::New
                } else {
                    way
                };
                if test || test_only {
                    let pr = BurnPrinter::new(true);
                    crate::disc::with_options(options(&media, true)?, || crate::disc::burn_data(&drive, &items, &label, way, close, &|s, p| pr.show(s, p)))?;
                    eprintln!("Essai réussi, rien n'a été écrit / test passed, nothing was written.");
                    if test_only {
                        return Ok(());
                    }
                }
                let pr = BurnPrinter::new(false);
                crate::disc::with_options(options(&media, false)?, || crate::disc::burn_data(&drive, &items, &label, way, close, &|s, p| pr.show(s, p)))?;
                eprintln!("{}", if verify { "Gravé et vérifié : le disque est bon. Disque éjecté / burned and checked: the disc is good. Disc ejected." } else { "Gravé, disque éjecté / burned, disc ejected." });
            }
            Ok(())
        }
        "copier" | "copy" => {
            let id = match drive {
                Some(d) => d,
                None => {
                    let list = crate::disc::drives();
                    list.iter()
                        .find(|d| d.media.as_ref().is_some_and(|m| !m.blank))
                        .or_else(|| list.first())
                        .map(|d| d.id.clone())
                        .ok_or_else(|| anyhow::anyhow!("err.disc_no_reader"))?
                }
            };
            let info = crate::disc::copy_info(&id)?;
            if info.sessions > 1 {
                ensure_tools(yes)?;
            }
            let out = out.unwrap_or_else(|| PathBuf::from(&info.out));
            eprintln!("Lecteur / drive : {id} — « {} », {} → {}", info.label, crate::journal::size(info.bytes), out.display());
            let last = std::sync::atomic::AtomicU32::new(0);
            let size = crate::disc::copy_to_iso(&id, &out, &|p| {
                if p >= last.load(std::sync::atomic::Ordering::Relaxed) + 10 || p == 100 {
                    last.store(p, std::sync::atomic::Ordering::Relaxed);
                    eprintln!("  copie / copy {p} %");
                }
            })?;
            println!("{}", out.display());
            eprintln!("Image ISO / ISO image : {} ({})", out.display(), crate::journal::size(size));
            Ok(())
        }
        "effacer" | "erase" => {
            ensure_tools(yes)?;
            let drive = match drive {
                Some(d) => d,
                None => {
                    let list = crate::disc::drives();
                    let burners: Vec<&crate::disc::Drive> = list.iter().filter(|d| d.burner).collect();
                    burners
                        .iter()
                        .find(|d| crate::disc::erase_problem(d.media.as_ref()).is_none())
                        .or_else(|| burners.first())
                        .map(|d| d.id.clone())
                        .ok_or_else(|| anyhow::anyhow!("err.disc_no_drive"))?
                }
            };
            let media = crate::disc::probe(&drive)?;
            eprintln!("Graveur / burner : {drive} — {}", media_text(&media));
            if let Some(k) = crate::disc::erase_problem(media.as_ref()) {
                bail!("{k}");
            }
            if !ask_yes("Tout effacer sur ce disque / erase everything on this disc ?", yes)? {
                bail!("err.install_cancelled");
            }
            let last = std::sync::atomic::AtomicU32::new(0);
            crate::disc::erase(&drive, full, &|_, p| {
                if p >= last.load(std::sync::atomic::Ordering::Relaxed) + 10 || p == 100 {
                    last.store(p, std::sync::atomic::Ordering::Relaxed);
                    eprintln!("  effacement / erasing {p} %");
                }
            })?;
            eprintln!("Effacé, disque éjecté / erased, disc ejected.");
            Ok(())
        }
        "graver-iso" | "burn-iso" | "graver-image" | "burn-image" => {
            let Some(iso) = pos.get(1).map(PathBuf::from) else { bail!("tamga disque graver-image <image> [--graveur ID] [--effacer] [--mot-de-passe MOT] [--oui]") };
            let info = crate::disc::image_info_with(&iso, password.as_deref())?;
            eprintln!("{} — {}", iso.display(), describe(&info));
            if info.sessions > 1 {
                bail!("err.discimg_sessions");
            }
            // Gravé secteur par secteur (musique, Vidéo CD…) : cdrdao sous Linux.
            let raw = info.raw && !(cfg!(windows) && info.iso);
            if cfg!(windows) && raw && !info.windows {
                bail!("err.discimg_windows_raw");
            }
            ensure_tools_for(yes, raw)?;
            let size = info.bytes;
            let drive = match drive {
                Some(d) => d,
                None => {
                    let list = crate::disc::drives();
                    crate::disc::pick_drive(&list, size, None).map(|d| d.id.clone()).ok_or_else(|| anyhow::anyhow!("err.disc_no_drive"))?
                }
            };
            let media = crate::disc::probe(&drive)?;
            eprintln!("Graveur / burner : {drive} — {}", media_text(&media));
            let problem = if raw { crate::disc::raw_problem(media.as_ref(), size / 2048, erase) } else { crate::disc::iso_problem(media.as_ref(), size, erase) };
            if let Some(k) = problem {
                if k == "err.disc_not_blank" {
                    eprintln!("{}", say(k));
                    bail!("err.disc_not_blank_cli");
                }
                bail!("{k}");
            }
            tell_options(&options(&media, false)?, &media);
            for n in 1..=copies {
                let erase = if n > 1 {
                    wait_next_disc(&drive, n, copies, &|m| if raw { crate::disc::raw_problem(m, size / 2048, false).is_none() } else { crate::disc::iso_problem(m, size, false).is_none() });
                    false
                } else {
                    erase
                };
                if test || test_only {
                    let pr = BurnPrinter::new(true);
                    crate::disc::with_options(options(&media, true)?, || crate::disc::burn_image_with(&drive, &iso, password.as_deref(), erase, close, &|s, p| pr.show(s, p)))?;
                    eprintln!("Essai réussi, rien n'a été écrit / test passed, nothing was written.");
                    if test_only {
                        return Ok(());
                    }
                }
                let pr = BurnPrinter::new(false);
                crate::disc::with_options(options(&media, false)?, || crate::disc::burn_image_with(&drive, &iso, password.as_deref(), erase, close, &|s, p| pr.show(s, p)))?;
                eprintln!("{}", if verify { "Gravé et vérifié : le disque est bon. Disque éjecté / burned and checked: the disc is good. Disc ejected." } else { "Gravé, disque éjecté / burned, disc ejected." });
            }
            Ok(())
        }
        "image" | "info" => {
            let Some(img) = pos.get(1).map(PathBuf::from) else { bail!("tamga disque image <image> [--mot-de-passe MOT]") };
            let info = crate::disc::image_info_with(&img, password.as_deref())?;
            println!("{}", describe(&info));
            if info.sessions > 1 {
                println!("{}", say("err.discimg_sessions"));
            } else if info.format == "iso" {
            } else if info.iso {
                println!("Se convertit en / converts to : .iso");
            } else {
                println!("Se convertit en / converts to : .bin + .cue");
            }
            if info.raw && !info.iso {
                println!("Se grave sur un CD, d'un coup / burns onto a CD, in one go{}", if info.windows { "" } else { " (Linux)" });
            }
            Ok(())
        }
        "convertir" | "convert" => {
            let Some(img) = pos.get(1).map(PathBuf::from) else { bail!("tamga disque convertir <image> [--out FICHIER] [--mot-de-passe MOT]") };
            let info = crate::disc::image_info_with(&img, password.as_deref())?;
            if info.format == "iso" {
                bail!("err.discimg_already_iso");
            }
            eprintln!("{} — {}", img.display(), describe(&info));
            let layout = crate::discimg::read_with(&img, password.as_deref())?;
            let target = match out {
                Some(o) if o.is_dir() => crate::discimg::default_out(&o.join(img.file_name().unwrap_or_default()), &layout),
                Some(o) => o,
                None => crate::discimg::default_out(&img, &layout),
            };
            let last = std::sync::atomic::AtomicU32::new(0);
            let c = crate::discimg::convert(&layout, &target, &|p| {
                if p >= last.load(std::sync::atomic::Ordering::Relaxed) + 10 || p == 100 {
                    last.store(p, std::sync::atomic::Ordering::Relaxed);
                    eprintln!("  conversion {p} %");
                }
            })?;
            println!("{}", c.out);
            for b in &c.bins {
                println!("{b}");
            }
            eprintln!("Converti / converted : {} ({})", c.out, crate::journal::size(c.bytes));
            Ok(())
        }
        "iso" => {
            let Some(dir) = pos.get(1) else { bail!("tamga disque iso <dossier> [--nom NOM] [--out FICHIER.iso]") };
            let info = crate::disc::folder_info(std::path::Path::new(dir))?;
            let out = out.unwrap_or_else(|| PathBuf::from(&info.out));
            let label = label.unwrap_or_else(|| info.label.clone());
            ensure_tools(yes)?;
            eprintln!("{} : {} fichier(s), {} → {}", info.name, info.files, crate::journal::size(info.bytes), out.display());
            let last = std::sync::atomic::AtomicU32::new(0);
            let size = crate::disc::make_iso(std::path::Path::new(&info.path), &out, &label, &|p| {
                if p >= last.load(std::sync::atomic::Ordering::Relaxed) + 10 || p == 100 {
                    last.store(p, std::sync::atomic::Ordering::Relaxed);
                    eprintln!("  {p} %");
                }
            })?;
            println!("{}", out.display());
            let fits = crate::disc::fits(size).map(|m| m.to_uppercase().replace("_DL", " double couche / dual layer").replace("_XL", " XL")).unwrap_or_else(|| "—".into());
            eprintln!("Image ISO / ISO image : {} ({}) — nom du disque / disc name : {} — tient sur / fits on : {}", out.display(), crate::journal::size(size), crate::disc::clean_label(&label), fits);
            Ok(())
        }
        _ => {
            print!("{}", crate::clihelp::help("disque", &help_lang()).unwrap_or_else(|| USAGE.to_string()));
            if action.is_empty() {
                Ok(())
            } else {
                bail!("action inconnue / unknown action : {action}")
            }
        }
    }
}

fn appimages_cmd(args: &[String]) -> Result<()> {
    use crate::appimageupdate as au;
    let mut pos: Vec<String> = Vec::new();
    let (mut json, mut yes) = (false, false);
    for x in args {
        match x.as_str() {
            "--json" => json = true,
            "--oui" | "--yes" | "-y" => yes = true,
            "--verbose" | "-v" => {
                let _ = crate::journal::enable(true, true);
            }
            o if o.starts_with('-') && o.len() > 1 => bail!("option inconnue / unknown option : {o}"),
            _ => pos.push(x.clone()),
        }
    }
    let sys = SystemInfo::detect();
    let net = crate::follow::Net::new();
    let mut st = au::load_settings();
    let action = pos.first().map(String::as_str).unwrap_or("liste");
    let pick = |items: &[au::AppImage], wanted: &[String]| -> Vec<au::AppImage> {
        if wanted.is_empty() {
            return items.to_vec();
        }
        items
            .iter()
            .filter(|a| wanted.iter().any(|w| {
                let full = std::fs::canonicalize(w).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                a.path == *w || a.path == full || a.file == *w || a.name.eq_ignore_ascii_case(w)
            }))
            .cloned()
            .collect()
    };
    let src_text = |a: &au::AppImage| match &a.source {
        Some(au::UpdateSource::Zsync { url }) => format!("zsync {url}"),
        Some(au::UpdateSource::GithubZsync { repo, tag, .. }) => format!("GitHub {repo} ({tag})"),
        Some(au::UpdateSource::Github { repo }) => format!("GitHub {repo}"),
        None => "? (tamga appimages source FICHIER https://github.com/…)".into(),
    };
    match action {
        "liste" | "list" => {
            let items = au::list(&st);
            if json {
                println!("{}", serde_json::to_string_pretty(&items)?);
                return Ok(());
            }
            for f in crate::appimages::folders(&st.folders) {
                eprintln!("Dossier / folder : {}  ({})", f.path.display(), f.why);
            }
            for a in &items {
                println!("{}  {}  {}", a.name, if a.version.is_empty() { "?" } else { &a.version }, a.path);
                eprintln!("    mises à jour / updates : {}", src_text(a));
            }
            if items.is_empty() {
                eprintln!("Aucune AppImage trouvée / no AppImage found.");
            }
            Ok(())
        }
        "verifier" | "vérifier" | "check" => {
            let items = pick(&au::list(&st), &pos[1..]);
            let checks: Vec<au::Check> = items.iter().map(|a| au::check(&net, a, &sys)).collect();
            if json {
                println!("{}", serde_json::to_string_pretty(&checks)?);
                return Ok(());
            }
            for (a, c) in items.iter().zip(&checks) {
                let what = match c.status.as_str() {
                    "up_to_date" => "à jour / up to date".to_string(),
                    "available" => format!("nouvelle version / new version {}", c.version.clone().unwrap_or_default()),
                    "no_source" => "ne dit pas où paraissent ses mises à jour / does not say where its updates are".to_string(),
                    _ => format!("erreur / error : {}", c.error.clone().unwrap_or_default()),
                };
                println!("{}  {}  {}", a.name, if a.version.is_empty() { "?" } else { &a.version }, what);
            }
            Ok(())
        }
        "maj" | "mettre-a-jour" | "update" => {
            let items = pick(&au::list(&st), &pos[1..]);
            let mut failed = 0;
            for a in &items {
                let c = au::check(&net, a, &sys);
                match c.status.as_str() {
                    "available" => {
                        eprintln!("→ {} {} → {}", a.name, a.version, c.version.clone().unwrap_or_default());
                        match au::update(&net, a, &c, &|_, _| {}) {
                            Ok(b) => {
                                println!("{}  {}", a.path, c.version.clone().unwrap_or_default());
                                eprintln!("  Ancienne version gardée / old version kept : {b}");
                                eprintln!("  tamga appimages corbeille {:?} (quand la nouvelle marche / when the new one works)", a.path);
                            }
                            Err(e) => {
                                failed += 1;
                                eprintln!("  {}", explain(&format!("{e:#}")));
                            }
                        }
                    }
                    "up_to_date" => eprintln!("{} : à jour / up to date", a.name),
                    "no_source" => eprintln!("{} : ne dit pas où paraissent ses mises à jour / does not say where its updates are", a.name),
                    _ => {
                        failed += 1;
                        eprintln!("{} : {}", a.name, c.error.clone().unwrap_or_default());
                    }
                }
            }
            if failed > 0 {
                bail!("{failed} AppImage non mise(s) à jour / not updated");
            }
            Ok(())
        }
        "ancienne" | "restore" => {
            let p = pos.get(1).context("tamga appimages ancienne FICHIER")?;
            let a = pick(&au::list(&st), std::slice::from_ref(p)).into_iter().next().context("err.appimage_unknown")?;
            au::restore(&a.path)?;
            eprintln!("Ancienne version remise / old version restored : {}", a.path);
            Ok(())
        }
        "corbeille" | "remove-old" => {
            let p = pos.get(1).context("tamga appimages corbeille FICHIER")?;
            let a = pick(&au::list(&st), std::slice::from_ref(p)).into_iter().next().context("err.appimage_unknown")?;
            au::remove_old(&a.path)?;
            eprintln!("Ancienne version mise à la Corbeille / old version moved to the Trash : {}", a.name);
            Ok(())
        }
        "source" => {
            let (p, url) = (pos.get(1).context("tamga appimages source FICHIER https://github.com/…")?, pos.get(2).context("https://github.com/…")?);
            let a = pick(&au::list(&st), std::slice::from_ref(p)).into_iter().next().context("err.appimage_unknown")?;
            let repo = match crate::sourcefetch::classify(url)? {
                crate::sourcefetch::Link::GitHub { repo, .. } => repo,
                _ => bail!("err.appimage_github_only"),
            };
            st.sources.insert(a.path.clone(), au::UpdateSource::Github { repo: repo.clone() });
            au::save_settings(&st)?;
            eprintln!("{} : GitHub {repo}", a.name);
            Ok(())
        }
        "dossier" | "folder" => {
            let p = pos.get(1).context("tamga appimages dossier CHEMIN")?;
            let full = std::fs::canonicalize(p)?;
            if !st.folders.contains(&full) {
                st.folders.push(full.clone());
            }
            au::save_settings(&st)?;
            eprintln!("Dossier ajouté / folder added : {}", full.display());
            let _ = yes;
            Ok(())
        }
        o => bail!("action inconnue / unknown action : {o}"),
    }
}
