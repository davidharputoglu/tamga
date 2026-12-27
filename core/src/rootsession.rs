//! Session administrateur : un seul mot de passe pour toutes les étapes d'un travail.
//! Administrator session: one password for every step of a task.
//!
//! Installer un programme depuis son code source demande plusieurs fois les droits d'administrateur
//! (outils de fabrication, installation capturée, installation du paquet). Sans session, pkexec
//! redemande le mot de passe à chaque fois. Avec une session, pkexec (ou sudo) lance une seule fois un
//! petit script `sh` qui reste ouvert et exécute, l'un après l'autre, les scripts que TAMGA lui envoie
//! par son entrée standard — rien n'est écrit dans un fichier que quelqu'un d'autre pourrait changer.
//! La session se ferme à la fin du travail (ou si TAMGA s'arrête : son entrée se ferme).
//!
//! Protocole : « TAMGA-RUN <n> », puis n octets de script ; le script tourne (sortie et erreurs
//! mêlées) ; puis « \x1eTAMGA-EXIT <code> ». « TAMGA-END » ferme la session.

use anyhow::{bail, Result};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Mutex;
use std::time::Duration;

/// Le script qui tourne en administrateur. `dd bs=1` lit exactement le script envoyé (pas un octet de
/// plus) ; chaque script tourne avec une entrée vide, dans « / ».
const HELPER: &str = r#"umask 022
d=$(mktemp -d "${TMPDIR:-/tmp}/tamga-admin.XXXXXX") || exit 1
chmod 700 "$d"
trap 'rm -rf "$d"' EXIT
printf 'TAMGA-READY\n'
while IFS= read -r l; do
  case "$l" in
    "TAMGA-RUN "*)
      n=${l#TAMGA-RUN }
      dd bs=1 count="$n" of="$d/s.sh" 2>/dev/null
      (cd / && sh "$d/s.sh") < /dev/null 2>&1
      printf '\036TAMGA-EXIT %s\n' "$?"
      ;;
    "TAMGA-END") exit 0 ;;
  esac
done
"#;

struct Session {
    child: Child,
    stdin: ChildStdin,
    lines: Receiver<String>,
}

static ACTIVE: Mutex<Option<Session>> = Mutex::new(None);

/// Une session est-elle ouverte ?
pub fn active() -> bool {
    ACTIVE.lock().map(|g| g.is_some()).unwrap_or(false)
}

/// Ferme la session à la fin d'un travail (même en cas d'erreur).
pub struct Guard;

impl Drop for Guard {
    fn drop(&mut self) {
        end();
    }
}

/// Ouvre une session (le mot de passe est demandé maintenant, une seule fois). Sans effet si TAMGA
/// tourne déjà en administrateur, ou si une session est déjà ouverte.
pub fn begin(elevation: crate::install::Elevation) -> Result<Guard> {
    if crate::install::is_root() || active() {
        return Ok(Guard);
    }
    let mut argv: Vec<String> = Vec::new();
    match elevation {
        crate::install::Elevation::Pkexec => {
            if crate::distro::which("pkexec").is_none() {
                bail!("err.no_pkexec");
            }
            argv.push("pkexec".into());
        }
        crate::install::Elevation::Sudo => argv.push("sudo".into()),
    }
    argv.extend(["sh".to_string(), "-c".to_string(), HELPER.to_string()]);
    crate::vlog!("administrateur", "ouverture de la session : {} sh -c …", argv[0]);
    let mut child = Command::new(&argv[0]).args(&argv[1..]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let stdin = child.stdin.take().ok_or_else(|| anyhow::anyhow!("stdin"))?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    if let Some(out) = child.stdout.take() {
        let tx = tx.clone();
        std::thread::spawn(move || {
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(l).is_err() {
                    break;
                }
            }
        });
    }
    if let Some(err) = child.stderr.take() {
        std::thread::spawn(move || {
            for l in BufReader::new(err).lines().map_while(Result::ok) {
                if tx.send(l).is_err() {
                    break;
                }
            }
        });
    }
    // Attente du mot de passe : la session est prête quand le script l'écrit.
    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(l) if l == "TAMGA-READY" => break,
            Ok(l) => crate::vlog!("administrateur", "{l}"),
            Err(RecvTimeoutError::Timeout) => {
                if let Some(st) = child.try_wait()? {
                    return Err(refused(st.code().unwrap_or(-1)));
                }
            }
            Err(RecvTimeoutError::Disconnected) => {
                let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(-1);
                return Err(refused(code));
            }
        }
    }
    crate::vlog!("administrateur", "session ouverte");
    *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Session { child, stdin, lines: rx });
    Ok(Guard)
}

fn refused(code: i32) -> anyhow::Error {
    // pkexec : 126 = fenêtre fermée / refus, 127 = mot de passe incorrect.
    if code == 126 || code == 127 || code == 1 {
        anyhow::anyhow!("err.install_cancelled")
    } else {
        anyhow::anyhow!("err.root_session: {code}")
    }
}

/// Ferme la session.
pub fn end() {
    let s = ACTIVE.lock().ok().and_then(|mut g| g.take());
    if let Some(mut s) = s {
        let _ = s.stdin.write_all(b"TAMGA-END\n");
        let _ = s.stdin.flush();
        drop(s.stdin);
        for _ in 0..50 {
            if matches!(s.child.try_wait(), Ok(Some(_))) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let _ = s.child.kill();
        let _ = s.child.wait();
        crate::vlog!("administrateur", "session fermée");
    }
}

/// Met une valeur entre apostrophes pour le shell.
fn sq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Script qui lance `argv` (sans pkexec ni sudo) dans `cwd`.
pub fn script_for(argv: &[String], cwd: Option<&std::path::Path>) -> String {
    let mut s = String::new();
    if let Some(d) = cwd {
        s.push_str(&format!("cd {} || exit 1\n", sq(&d.to_string_lossy())));
    }
    s.push_str("exec");
    for a in argv {
        s.push(' ');
        s.push_str(&sq(a));
    }
    s.push('\n');
    s
}

/// Lance une commande d'administrateur dans la session ouverte : `argv` commence par « pkexec » ou
/// « sudo » (enlevés ici). None s'il n'y a pas de session (la commande se lance alors comme avant).
pub fn run_elevated(argv: &[String], cwd: Option<&std::path::Path>, on_line: &mut dyn FnMut(String)) -> Option<Result<i32>> {
    let first = argv.first()?;
    if first != "pkexec" && first != "sudo" {
        return None;
    }
    // « sudo env A=B cmd » et « pkexec env … » : gardés tels quels après pkexec/sudo.
    let rest = &argv[1..];
    let mut g = ACTIVE.lock().ok()?;
    let s = g.as_mut()?;
    Some(run_in(s, &script_for(rest, cwd), on_line))
}

/// Lance un script d'administrateur dans la session ouverte (None sans session).
pub fn run_script(script: &str, on_line: &mut dyn FnMut(String)) -> Option<Result<i32>> {
    let mut g = ACTIVE.lock().ok()?;
    let s = g.as_mut()?;
    Some(run_in(s, script, on_line))
}

fn run_in(s: &mut Session, script: &str, on_line: &mut dyn FnMut(String)) -> Result<i32> {
    crate::vlog!("administrateur", "$ {}", script.lines().last().unwrap_or(""));
    s.stdin.write_all(format!("TAMGA-RUN {}\n", script.len()).as_bytes())?;
    s.stdin.write_all(script.as_bytes())?;
    s.stdin.flush()?;
    loop {
        match s.lines.recv() {
            Ok(l) => {
                let (before, marker) = match l.find("\u{1e}TAMGA-EXIT ") {
                    Some(i) => (&l[..i], Some(&l[i + "\u{1e}TAMGA-EXIT ".len()..])),
                    None => (l.as_str(), None),
                };
                if !before.is_empty() || marker.is_none() {
                    crate::vlog!("administrateur", "{before}");
                    on_line(before.to_string());
                }
                if let Some(code) = marker {
                    return Ok(code.trim().parse().unwrap_or(-1));
                }
            }
            Err(_) => bail!("err.root_session: fermée / closed"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts() {
        let argv: Vec<String> = ["dnf", "install", "-y", "/tmp/a b/x'y.rpm"].iter().map(|s| s.to_string()).collect();
        assert_eq!(script_for(&argv, None), "exec 'dnf' 'install' '-y' '/tmp/a b/x'\\''y.rpm'\n");
        assert!(script_for(&argv, Some(std::path::Path::new("/srv/x"))).starts_with("cd '/srv/x' || exit 1\n"));
        // Sans session, rien n'est lancé ici.
        let mut lines = Vec::new();
        assert!(run_elevated(&["pkexec".to_string(), "true".to_string()], None, &mut |l| lines.push(l)).is_none());
        assert!(run_elevated(&["true".to_string()], None, &mut |l| lines.push(l)).is_none());
    }

    /// Le script d'administrateur lui-même, lancé sans droits : chaque script envoyé tourne, sa sortie
    /// revient, puis son code ; le suivant aussi.
    #[test]
    fn helper_protocol() {
        if crate::distro::which("dd").is_none() {
            return;
        }
        let mut child = Command::new("sh").args(["-c", HELPER]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        let stdin = child.stdin.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let out = child.stdout.take().unwrap();
        std::thread::spawn(move || {
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = tx.send(l);
            }
        });
        assert_eq!(rx.recv().unwrap(), "TAMGA-READY");
        let mut s = Session { child, stdin, lines: rx };
        let mut got = Vec::new();
        assert_eq!(run_in(&mut s, "echo un\necho deux >&2\nprintf 'sans fin de ligne'\nexit 3\n", &mut |l| got.push(l)).unwrap(), 3);
        assert_eq!(got, vec!["un", "deux", "sans fin de ligne"]);
        got.clear();
        let argv: Vec<String> = ["printf", "%s\\n", "l'apostrophe"].iter().map(|s| s.to_string()).collect();
        assert_eq!(run_in(&mut s, &script_for(&argv, Some(std::path::Path::new("/"))), &mut |l| got.push(l)).unwrap(), 0);
        assert_eq!(got, vec!["l'apostrophe"]);
        // Un script qui essaie de lire l'entrée n'avale pas la suite du protocole.
        got.clear();
        assert_eq!(run_in(&mut s, "cat; echo fini\n", &mut |l| got.push(l)).unwrap(), 0);
        assert_eq!(got, vec!["fini"]);
        let _ = s.stdin.write_all(b"TAMGA-END\n");
        drop(s.stdin);
        assert!(s.child.wait().unwrap().success());
    }
}
