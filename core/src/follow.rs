//! Suivre un logiciel : TAMGA surveille la source d'un éditeur (dépôt APT ou RPM signé, fichier de
//! mises à jour d'un programme Electron, versions publiées d'un projet GitHub, simple lien), vérifie
//! ce qu'il télécharge (signature de l'éditeur, ou empreinte publiée, ou au moins HTTPS), convertit
//! le logiciel pour cet ordinateur s'il le faut et l'installe. Quand une nouvelle version paraît,
//! TAMGA la propose (réglage par défaut) ou l'installe seul.
//!
//! Follow a piece of software: TAMGA watches a publisher's source (signed APT or RPM repository,
//! Electron update file, GitHub releases, plain link), checks what it downloads, converts it for this
//! computer if needed and installs it. New versions are offered (default) or installed automatically.

use crate::distro::SystemInfo;
use crate::model::Format;
use crate::signature::{KeyInfo, Keyring};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};
use std::cmp::Ordering;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/* ------------------------------------------------------------------ données */

/// D'où vient le logiciel.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Source {
    /// Dépôt APT : adresse, version de la distribution (« stable », ou « ./ » pour un dépôt « plat »),
    /// section (« main ») et nom du paquet.
    Apt { base: String, suite: String, component: String, package: String },
    /// Dépôt RPM (le dossier qui contient repodata/) et nom du paquet.
    Rpm { base: String, package: String },
    /// Fichier de mises à jour d'un programme Electron (latest-linux.yml).
    Feed { url: String },
    /// Dernière version publiée d'un projet GitHub (« propriétaire/projet »).
    Github { repo: String },
    /// Simple lien de téléchargement.
    Url { url: String },
    /// Code source d'un projet (GitHub, GitLab, Codeberg…) : TAMGA le fabrique et l'installe à chaque
    /// nouvelle version publiée.
    Code { url: String },
}

impl Source {
    /// Texte court pour l'afficher.
    pub fn describe(&self) -> String {
        match self {
            Source::Apt { base, suite, component, package } => format!("APT {base} {suite} {component} · {package}"),
            Source::Rpm { base, package } => format!("RPM {base} · {package}"),
            Source::Feed { url } => format!("Electron {url}"),
            Source::Github { repo } => format!("GitHub {repo}"),
            Source::Url { url } => url.clone(),
            Source::Code { url } => format!("Code source / source code {url}"),
        }
    }
}

/// Ce qui garantit que le fichier téléchargé est bien celui de l'éditeur.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "level", rename_all = "snake_case")]
pub enum Guarantee {
    /// Signé avec la clé de l'éditeur importée dans TAMGA (empreinte et nom de la clé).
    Signed {
        fingerprint: String,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        signer: String,
    },
    /// Empreinte (SHA-256 ou SHA-512) publiée par l'éditeur, vérifiée.
    Checksum,
    /// Seulement le HTTPS (personne n'a pu modifier le fichier en route, mais rien de plus).
    Https,
}

/// Une version disponible.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub file_name: String,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default)]
    pub sha512: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    pub guarantee: Guarantee,
    /// Simple lien : ce qui change quand le fichier change (ETag, date, taille).
    #[serde(default)]
    pub mark: Option<String>,
    /// Fichiers publiés à côté (versions GitHub) : signature du fichier, liste d'empreintes et sa
    /// signature.
    #[serde(default, skip_serializing_if = "Companions::is_empty")]
    pub extra: Companions,
}

/// Fichiers publiés à côté d'un fichier téléchargeable (versions GitHub).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Companions {
    /// Signature OpenPGP du fichier (« fichier.asc », « .sig », « .gpg »).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sig_url: Option<String>,
    /// Liste d'empreintes (« SHA256SUMS », « checksums.txt », « fichier.sha256 »…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sums_url: Option<String>,
    /// Signature de cette liste.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sums_sig_url: Option<String>,
}

impl Companions {
    pub fn is_empty(&self) -> bool {
        self.sig_url.is_none() && self.sums_url.is_none() && self.sums_sig_url.is_none()
    }
}

/// Fichiers publiés à côté de `file` dans une version GitHub.
pub fn companions_of(assets: &[serde_json::Value], file: &str) -> Companions {
    let url_of = |n: &str| assets.iter().find(|a| a["name"].as_str() == Some(n)).and_then(|a| a["browser_download_url"].as_str()).map(str::to_string);
    let sig_of = |n: &str| ["asc", "sig", "gpg"].iter().find_map(|e| url_of(&format!("{n}.{e}")));
    let names: Vec<String> = assets.iter().filter_map(|a| a["name"].as_str().map(str::to_string)).collect();
    let file_low = file.to_ascii_lowercase();
    let sums_name = names.iter().find(|n| {
        let l = n.to_ascii_lowercase();
        l == format!("{file_low}.sha256") || l == format!("{file_low}.sha256sum") || l == format!("{file_low}.sha256.txt") || l == format!("{file_low}.digest")
    }).or_else(|| names.iter().find(|n| {
        let l = n.to_ascii_lowercase();
        ["sha256sums", "sha256sums.txt", "sha256sum.txt", "sha256.txt", "checksums.txt", "checksums.sha256", "sha256-checksums.txt"].contains(&l.as_str()) || l.ends_with("_checksums.txt") || l.ends_with("-checksums.txt") || l.ends_with("_sha256sums.txt") || l.ends_with(".sha256sums")
    }));
    Companions {
        sig_url: sig_of(file),
        sums_url: sums_name.and_then(|n| url_of(n)),
        sums_sig_url: sums_name.and_then(|n| sig_of(n)),
    }
}

/// Empreinte SHA-256 de `file` dans une liste d'empreintes (« hex  fichier », « hex *fichier »,
/// « SHA256 (fichier) = hex », ou un fichier .sha256 qui ne contient que l'empreinte).
pub fn sha256_in_sums(text: &str, file: &str) -> Option<String> {
    let is_hex = |h: &str| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit());
    let mut only: Option<String> = None;
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with('#') {
            continue;
        }
        if let Some(rest) = l.strip_prefix("SHA256 (") {
            if let Some((name, h)) = rest.split_once(") = ") {
                if name.rsplit('/').next() == Some(file) && is_hex(h.trim()) {
                    return Some(h.trim().to_ascii_lowercase());
                }
            }
            continue;
        }
        let mut parts = l.split_whitespace();
        let (Some(h), name) = (parts.next(), parts.next()) else { continue };
        if !is_hex(h) {
            continue;
        }
        match name {
            Some(n) if n.trim_start_matches('*').trim_start_matches("./").rsplit('/').next() == Some(file) => return Some(h.to_ascii_lowercase()),
            None => only = Some(h.to_ascii_lowercase()),
            _ => {}
        }
    }
    // Fichier « fichier.sha256 » avec l'empreinte seule.
    only
}

/// Un logiciel suivi.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Followed {
    /// Nom court (unique) : « freebuff ».
    pub id: String,
    pub source: Source,
    /// Une clé de l'éditeur a été importée (fichier `cles/<id>.key`).
    #[serde(default)]
    pub key: bool,
    /// Version installée par TAMGA.
    #[serde(default)]
    pub installed: Option<String>,
    /// Simple lien : marque du fichier installé.
    #[serde(default)]
    pub installed_mark: Option<String>,
    /// Dernière version trouvée chez l'éditeur.
    #[serde(default)]
    pub latest: Option<Release>,
    /// Dernière vérification (secondes depuis 1970).
    #[serde(default)]
    pub checked: Option<u64>,
    /// Erreur de la dernière vérification.
    #[serde(default)]
    pub error: Option<String>,
    /// Confié au gestionnaire de mises à jour du système : ses mises à jour arrivent avec celles du
    /// système (dépôt de l'éditeur, ou dépôt local de TAMGA), TAMGA ne les installe plus lui-même.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<crate::sysrepo::Mode>,
}

impl Followed {
    /// Une nouvelle version attend d'être installée.
    pub fn update_available(&self) -> bool {
        let Some(l) = &self.latest else { return false };
        match &self.source {
            Source::Url { .. } => l.mark.is_some() && l.mark != self.installed_mark,
            _ => match &self.installed {
                None => true,
                Some(i) => version_cmp(&l.version, i) == Ordering::Greater,
            },
        }
    }
}

/// Tous les logiciels suivis (fichier `suivi.json`).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Follows {
    #[serde(default)]
    pub items: Vec<Followed>,
    /// Installer les mises à jour dès qu'elles paraissent (le mot de passe administrateur est demandé).
    /// Par défaut : non, TAMGA prévient et l'utilisateur choisit.
    #[serde(default)]
    pub auto_install: bool,
}

/// Dossier de TAMGA pour le suivi : ~/.config/tamga/suivi (Linux).
pub fn dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("tamga").join("suivi")
}

fn state_path() -> PathBuf {
    dir().join("suivi.json")
}

/// Dossier des clés, quand ce n'est pas celui de l'utilisateur (le service du dépôt local les lit dans
/// /etc/tamga/suivi).
static KEY_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

pub fn use_key_dir(p: PathBuf) {
    let _ = KEY_DIR.set(p);
}

fn key_path(id: &str) -> PathBuf {
    match KEY_DIR.get() {
        Some(d) => d.join(format!("{id}.key")),
        None => dir().join("cles").join(format!("{id}.key")),
    }
}

/// Fichier de la clé de l'éditeur d'un logiciel suivi.
pub fn key_file(id: &str) -> PathBuf {
    key_path(id)
}

pub fn load() -> Follows {
    std::fs::read(state_path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn save(f: &Follows) -> Result<()> {
    let p = state_path();
    std::fs::create_dir_all(p.parent().unwrap())?;
    let tmp = p.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_vec_pretty(f)?)?;
    std::fs::rename(&tmp, &p)?;
    Ok(())
}

/// Nom court tiré d'un nom de paquet ou d'un projet : minuscules, chiffres, « - ».
pub fn make_id(s: &str) -> String {
    let mut id: String = s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while id.contains("--") {
        id = id.replace("--", "-");
    }
    let id = id.trim_matches('-').to_string();
    if id.is_empty() {
        "logiciel".into()
    } else {
        id
    }
}

/// Garde la clé de l'éditeur pour ce logiciel. Retourne ses empreintes (à comparer avec celles
/// annoncées sur le site de l'éditeur).
pub fn store_key(id: &str, bytes: &[u8]) -> Result<Vec<KeyInfo>> {
    let ring = Keyring::parse(bytes)?;
    let p = key_path(id);
    std::fs::create_dir_all(p.parent().unwrap())?;
    std::fs::write(&p, bytes)?;
    Ok(ring.info())
}

/// Clés de l'éditeur d'un logiciel suivi (aucune si elles n'ont pas été importées).
pub fn keyring_of(f: &Followed) -> Result<Option<Keyring>> {
    keyring(f)
}

fn keyring(f: &Followed) -> Result<Option<Keyring>> {
    if !f.key {
        return Ok(None);
    }
    let b = std::fs::read(key_path(&f.id)).context("err.follow_key_missing")?;
    Ok(Some(Keyring::parse(&b)?))
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/* ------------------------------------------------------------------ versions */

/// Compare deux versions de paquet comme dpkg (« 1:2.0-3 », « 1.10 » > « 1.9 », « 1.0~rc1 » < « 1.0 »).
/// Convient aussi aux versions rpm, Arch et aux numéros de GitHub (« v1.2.3 »).
pub fn version_cmp(a: &str, b: &str) -> Ordering {
    let split = |v: &str| -> (u64, String, String) {
        let v = v.trim().trim_start_matches(['v', 'V']);
        let (epoch, rest) = match v.split_once(':') {
            Some((e, r)) if !e.is_empty() && e.bytes().all(|c| c.is_ascii_digit()) => (e.parse().unwrap_or(0), r),
            _ => (0, v),
        };
        match rest.rsplit_once('-') {
            Some((u, r)) => (epoch, u.to_string(), r.to_string()),
            None => (epoch, rest.to_string(), String::new()),
        }
    };
    let (ea, ua, ra) = split(a);
    let (eb, ub, rb) = split(b);
    ea.cmp(&eb).then_with(|| verrevcmp(&ua, &ub)).then_with(|| verrevcmp(&ra, &rb))
}

fn order(c: Option<u8>) -> i32 {
    match c {
        None => 0,
        Some(b'~') => -1,
        Some(c) if c.is_ascii_digit() => 0,
        Some(c) if c.is_ascii_alphabetic() => c as i32,
        Some(c) => c as i32 + 256,
    }
}

fn verrevcmp(a: &str, b: &str) -> Ordering {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        while (i < a.len() && !a[i].is_ascii_digit()) || (j < b.len() && !b[j].is_ascii_digit()) {
            let (ac, bc) = (order(a.get(i).copied()), order(b.get(j).copied()));
            if ac != bc {
                return ac.cmp(&bc);
            }
            i += 1;
            j += 1;
        }
        while i < a.len() && a[i] == b'0' {
            i += 1;
        }
        while j < b.len() && b[j] == b'0' {
            j += 1;
        }
        let mut first_diff = Ordering::Equal;
        while i < a.len() && a[i].is_ascii_digit() && j < b.len() && b[j].is_ascii_digit() {
            if first_diff == Ordering::Equal {
                first_diff = a[i].cmp(&b[j]);
            }
            i += 1;
            j += 1;
        }
        if i < a.len() && a[i].is_ascii_digit() {
            return Ordering::Greater;
        }
        if j < b.len() && b[j].is_ascii_digit() {
            return Ordering::Less;
        }
        if first_diff != Ordering::Equal {
            return first_diff;
        }
    }
    Ordering::Equal
}

/* ------------------------------------------------------------------ réseau */

/// Accès au réseau : HTTPS seulement, tailles limitées.
pub struct Net {
    agent: ureq::Agent,
}

/// Taille maximale d'une liste de paquets ou d'un fichier de mises à jour.
const META_MAX: u64 = 256 * 1024 * 1024;
/// Taille maximale d'un paquet téléchargé.
const FILE_MAX: u64 = 4 * 1024 * 1024 * 1024;

impl Default for Net {
    fn default() -> Self {
        Self::new()
    }
}

impl Net {
    pub fn new() -> Net {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(120))
            .redirects(10)
            .try_proxy_from_env(true)
            .user_agent(&format!("TAMGA/{} (follow)", crate::TAMGA_VERSION))
            .build();
        Net { agent }
    }

    fn call(&self, url: &str, method: &str) -> Result<Option<ureq::Response>> {
        if !url.starts_with("https://") {
            bail!("err.follow_not_https");
        }
        crate::vlog!("suivi", "{method} {url}");
        let req = self.agent.request(method, url).set("Accept", "*/*");
        let api = url.starts_with("https://api.github.com/");
        let req = if api { req.set("Accept", "application/vnd.github+json") } else { req };
        // Jeton GitHub donné par l'utilisateur (GITHUB_TOKEN ou GH_TOKEN) : plus de 60 questions par heure.
        // Envoyé seulement à l'API de GitHub.
        let token = if api { ["GITHUB_TOKEN", "GH_TOKEN"].iter().find_map(|v| std::env::var(v).ok().filter(|t| !t.trim().is_empty())) } else { None };
        let req = match &token {
            Some(t) => req.set("Authorization", &format!("Bearer {}", t.trim())),
            None => req,
        };
        match req.call() {
            Ok(r) => Ok(Some(r)),
            Err(ureq::Error::Status(404, _)) | Err(ureq::Error::Status(410, _)) => Ok(None),
            Err(ureq::Error::Status(code, r)) if api && (code == 429 || (code == 403 && r.header("x-ratelimit-remaining") == Some("0"))) => {
                crate::vlog!("suivi", "HTTP {code} : limite de GitHub atteinte / GitHub rate limit");
                bail!("err.github_limit")
            }
            Err(ureq::Error::Status(code, _)) => bail!("HTTP {code} : {url}"),
            Err(e) => bail!("réseau / network : {e}"),
        }
    }

    /// Contenu d'une adresse (None si elle n'existe pas).
    pub fn try_get(&self, url: &str) -> Result<Option<Vec<u8>>> {
        let Some(r) = self.call(url, "GET")? else { return Ok(None) };
        let mut v = Vec::new();
        r.into_reader().take(META_MAX + 1).read_to_end(&mut v)?;
        if v.len() as u64 > META_MAX {
            bail!("fichier trop grand / file too large : {url}");
        }
        Ok(Some(v))
    }

    pub fn get(&self, url: &str) -> Result<Vec<u8>> {
        self.try_get(url)?.with_context(|| format!("HTTP 404 : {url}"))
    }

    /// Lecture au fil du téléchargement (pour n'en lire que le début, comme l'en-tête d'un .rpm).
    pub fn open(&self, url: &str) -> Result<Box<dyn Read + Send>> {
        let r = self.call(url, "GET")?.with_context(|| format!("HTTP 404 : {url}"))?;
        Ok(Box::new(r.into_reader().take(FILE_MAX)))
    }

    /// En-têtes d'un fichier : marque qui change avec lui (ETag, date, taille), nom, taille, adresse finale.
    pub fn head(&self, url: &str) -> Result<(Option<String>, String, Option<u64>, String)> {
        let r = match self.call(url, "HEAD") {
            Ok(Some(r)) => r,
            // Certains serveurs refusent HEAD : on lit seulement les en-têtes d'un GET.
            _ => self.call(url, "GET")?.with_context(|| format!("HTTP 404 : {url}"))?,
        };
        let final_url = r.get_url().to_string();
        let size = r.header("content-length").and_then(|v| v.parse().ok());
        let etag = r.header("etag").map(|s| s.trim_matches('"').to_string());
        let modified = r.header("last-modified").map(str::to_string);
        let mark = etag.or(modified).or_else(|| size.map(|s: u64| format!("taille {s}")));
        let name = r
            .header("content-disposition")
            .and_then(|d| d.split(';').find_map(|p| p.trim().strip_prefix("filename=").map(|f| f.trim_matches('"').to_string())))
            .unwrap_or_else(|| file_name_of(&final_url));
        Ok((mark, name, size, final_url))
    }

    /// Télécharge un fichier dans `dest`. Retourne ses empreintes SHA-256 et SHA-512 (hexadécimal).
    pub fn download(&self, url: &str, dest: &Path, progress: &dyn Fn(u64, Option<u64>)) -> Result<(String, String, u64)> {
        let r = self.call(url, "GET")?.with_context(|| format!("HTTP 404 : {url}"))?;
        let total = r.header("content-length").and_then(|v| v.parse().ok());
        let tmp = dest.with_extension("part");
        let mut out = std::fs::File::create(&tmp)?;
        let mut rd = r.into_reader().take(FILE_MAX);
        let (mut h256, mut h512) = (Sha256::new(), Sha512::new());
        let mut buf = vec![0u8; 256 * 1024];
        let mut done = 0u64;
        let mut last = std::time::Instant::now();
        loop {
            let n = rd.read(&mut buf)?;
            if n == 0 {
                break;
            }
            h256.update(&buf[..n]);
            h512.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            done += n as u64;
            if last.elapsed() > Duration::from_millis(250) {
                progress(done, total);
                last = std::time::Instant::now();
            }
        }
        out.flush()?;
        drop(out);
        progress(done, total);
        if let Some(t) = total {
            if done != t {
                let _ = std::fs::remove_file(&tmp);
                bail!("téléchargement incomplet / incomplete download : {url}");
            }
        }
        std::fs::rename(&tmp, dest)?;
        Ok((hex::encode(h256.finalize()), hex::encode(h512.finalize()), done))
    }
}

fn file_name_of(url: &str) -> String {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or("");
    let name = percent_decode(name);
    if name.is_empty() {
        "telechargement".into()
    } else {
        name
    }
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Adresse relative (« fichier.deb », « ../x.deb ») résolue par rapport à l'adresse `base`.
fn join_url(base: &str, rel: &str) -> String {
    if rel.starts_with("https://") || rel.starts_with("http://") {
        return rel.to_string();
    }
    let base = base.split(['?', '#']).next().unwrap_or(base);
    if let Some(r) = rel.strip_prefix('/') {
        // depuis la racine du site
        let after = base.find("://").map(|i| i + 3).unwrap_or(0);
        let root_end = base[after..].find('/').map(|i| after + i).unwrap_or(base.len());
        return format!("{}/{}", &base[..root_end], r);
    }
    let dir = &base[..base.rfind('/').map(|i| i + 1).unwrap_or(base.len())];
    format!("{dir}{rel}")
}

/* ------------------------------------------------------------------ reconnaître une source */

/// Ce que l'utilisateur a donné, compris par TAMGA.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Detected {
    pub source: Source,
    /// Adresse de la clé de l'éditeur, si la source l'indique (fichier .repo : « gpgkey= »).
    pub key_url: Option<String>,
    /// Nom proposé pour le suivi.
    pub id: String,
    /// Le nom du paquet reste à choisir (dépôt APT ou RPM).
    pub needs_package: bool,
}

/// Suivre le code source d'un projet (GitHub, GitLab, Codeberg) : il est fabriqué à chaque nouvelle
/// version publiée.
pub fn detect_code(input: &str) -> Result<Detected> {
    let link = crate::sourcefetch::classify(input)?;
    let (url, name) = match &link {
        crate::sourcefetch::Link::GitHub { repo, .. } => (format!("https://github.com/{repo}"), repo.rsplit('/').next().unwrap_or(repo).to_string()),
        crate::sourcefetch::Link::GitLab { host, path } => (format!("https://{host}/{path}"), path.rsplit('/').next().unwrap_or(path).to_string()),
        crate::sourcefetch::Link::Gitea { host, repo } => (format!("https://{host}/{repo}"), repo.rsplit('/').next().unwrap_or(repo).to_string()),
        _ => bail!("err.source_follow_link"),
    };
    Ok(Detected { source: Source::Code { url }, key_url: None, id: make_id(&name), needs_package: false })
}

/// Comprend une source : ligne « deb … » d'APT, contenu ou adresse d'un fichier .repo, adresse d'un
/// projet GitHub, d'un fichier latest-linux.yml, ou d'un paquet. `package` : nom du paquet (dépôts).
pub fn detect_source(input: &str, package: Option<&str>, net: &Net) -> Result<Detected> {
    let input = input.trim();
    let pkg = package.map(str::trim).filter(|p| !p.is_empty()).map(str::to_string);
    // Ligne d'APT : « deb [signed-by=… arch=…] https://… suite section… »
    if input.starts_with("deb ") || input.starts_with("deb\t") || input.starts_with("Types:") {
        let (base, suite, component) = parse_apt_source(input).context("err.follow_bad_apt")?;
        let id = make_id(pkg.as_deref().unwrap_or_else(|| host_name(&base)));
        // La clé nommée par « signed-by= », si elle est déjà sur cet ordinateur (dépôt ajouté avant).
        let key_url = apt_signed_by(input).filter(|k| std::path::Path::new(k).is_file());
        return Ok(Detected { source: Source::Apt { base, suite, component, package: pkg.clone().unwrap_or_default() }, key_url, id, needs_package: pkg.is_none() });
    }
    // Fichier .repo (dnf, zypper) : son contenu, ou son adresse.
    if input.starts_with('[') && input.contains("baseurl") {
        return detect_repo_file(input, pkg);
    }
    if input.ends_with(".repo") {
        let text = String::from_utf8_lossy(&net.get(input)?).into_owned();
        return detect_repo_file(&text, pkg);
    }
    // Projet GitHub
    let gh = input.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.");
    if let Some(rest) = gh.strip_prefix("github.com/") {
        let parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
        if parts.len() >= 2 {
            let repo = format!("{}/{}", parts[0], parts[1].trim_end_matches(".git"));
            return Ok(Detected { id: make_id(parts[1]), source: Source::Github { repo }, key_url: None, needs_package: false });
        }
    }
    if !input.starts_with("https://") {
        bail!("err.follow_not_https");
    }
    // Fichier de mises à jour d'electron-builder
    let path = input.split(['?', '#']).next().unwrap_or(input);
    if path.ends_with(".yml") || path.ends_with(".yaml") {
        let yml = String::from_utf8_lossy(&net.get(input)?).into_owned();
        let r = parse_feed(&yml, input)?;
        let id = make_id(name_part(&r.file_name));
        return Ok(Detected { source: Source::Feed { url: input.to_string() }, key_url: None, id, needs_package: false });
    }
    // Page d'un projet GitLab ou Codeberg : pas un fichier ; son code source peut être suivi (--code).
    if matches!(crate::sourcefetch::classify(input), Ok(crate::sourcefetch::Link::GitLab { .. } | crate::sourcefetch::Link::Gitea { .. })) {
        bail!("err.follow_code_only");
    }
    // Simple lien
    let (_, name, _, _) = net.head(input)?;
    Ok(Detected { id: make_id(name_part(&name)), source: Source::Url { url: input.to_string() }, key_url: None, needs_package: false })
}

/// « Freebuff-0_0_211-linux-amd64.deb » → « Freebuff ».
fn name_part(file: &str) -> &str {
    let end = file.find(['_', '.']).unwrap_or(file.len());
    let base = &file[..end];
    // « code-1.96.0-… » : on s'arrête au premier « -chiffre ».
    match base.char_indices().find(|(i, c)| *c == '-' && base[i + 1..].starts_with(|d: char| d.is_ascii_digit())) {
        Some((i, _)) => &base[..i],
        None => base,
    }
}

fn host_name(url: &str) -> &str {
    let after = url.find("://").map(|i| i + 3).unwrap_or(0);
    let host = url[after..].split('/').next().unwrap_or("");
    host.trim_start_matches("www.").trim_start_matches("repo.").trim_start_matches("packages.").trim_start_matches("download.").split('.').next().unwrap_or(host)
}

/// Ligne « deb [options] adresse suite section… » ou bloc deb822 (« Types: deb / URIs: / Suites: / Components: »).
pub fn parse_apt_source(text: &str) -> Option<(String, String, String)> {
    if text.starts_with("Types:") {
        let field = |k: &str| text.lines().find_map(|l| l.strip_prefix(k).map(|v| v.trim().to_string()));
        let base = field("URIs:")?.split_whitespace().next()?.to_string();
        let suite = field("Suites:")?.split_whitespace().next()?.to_string();
        let comp = field("Components:").and_then(|c| c.split_whitespace().next().map(str::to_string)).unwrap_or_default();
        return Some((base.trim_end_matches('/').to_string(), suite, comp));
    }
    let line = text.lines().find(|l| l.trim_start().starts_with("deb "))?.trim();
    let mut rest = line[4..].trim();
    if rest.starts_with('[') {
        rest = rest[rest.find(']')? + 1..].trim();
    }
    let mut w = rest.split_whitespace();
    let base = w.next()?.trim_end_matches('/').to_string();
    let suite = w.next()?.to_string();
    let comp = w.next().unwrap_or("").to_string();
    Some((base, suite, comp))
}

/// Fichier de clé d'une source APT : option « signed-by=… » ou champ « Signed-By: » (chemin absolu ;
/// pas une empreinte ni une clé écrite dans le fichier).
pub fn apt_signed_by(text: &str) -> Option<String> {
    let v = if text.starts_with("Types:") {
        text.lines().find_map(|l| l.strip_prefix("Signed-By:"))?.trim().to_string()
    } else {
        let line = text.lines().find(|l| l.trim_start().starts_with("deb "))?.trim();
        let opts = line[4..].trim().strip_prefix('[')?;
        let opts = &opts[..opts.find(']')?];
        opts.split_whitespace().find_map(|o| o.strip_prefix("signed-by="))?.to_string()
    };
    let first = v.split(',').next()?.trim();
    first.starts_with('/').then(|| first.to_string())
}

fn detect_repo_file(text: &str, pkg: Option<String>) -> Result<Detected> {
    let field = |k: &str| {
        text.lines().find_map(|l| {
            let (a, b) = l.split_once('=')?;
            (a.trim() == k).then(|| b.trim().to_string())
        })
    };
    let base = field("baseurl").context("err.follow_bad_repo")?;
    let base = base.split_whitespace().next().unwrap_or("").replace("$basearch", std::env::consts::ARCH).trim_end_matches('/').to_string();
    let key_url = field("gpgkey").map(|k| k.split_whitespace().next().unwrap_or("").to_string()).filter(|k| k.starts_with("https://"));
    let id = make_id(pkg.as_deref().unwrap_or_else(|| host_name(&base)));
    Ok(Detected { needs_package: pkg.is_none(), source: Source::Rpm { base, package: pkg.unwrap_or_default() }, key_url, id })
}

/* ------------------------------------------------------------------ écran simple : regarder une adresse */

/// Clé de l'éditeur trouvée par TAMGA (vérifiée : elle a bien signé le dépôt).
#[derive(Clone, Debug, Serialize)]
pub struct FoundKey {
    /// Adresse (ou fichier) de la clé, à donner pour suivre le logiciel.
    pub url: String,
    /// « source » (indiquée par la source ou déjà sur cet ordinateur), « site » (sur le site du
    /// dépôt), « keyserver » (serveur de clés, trouvée par l'empreinte de la signature).
    pub origin: String,
    pub keys: Vec<KeyInfo>,
}

/// Ce que TAMGA a trouvé derrière une adresse, avant de suivre le logiciel.
#[derive(Clone, Debug, Serialize)]
pub struct Probe {
    pub detected: Detected,
    /// Paquets du dépôt (APT, RPM) : le proposé d'abord, puis par ordre alphabétique.
    pub packages: Vec<String>,
    /// Paquet proposé : le seul du dépôt, ou celui dont le nom est dans l'adresse.
    pub suggested: Option<String>,
    /// Clé de l'éditeur, trouvée et vérifiée.
    pub key: Option<FoundKey>,
    /// Dépôt signé dont la clé n'a pas été trouvée : il faut la donner.
    pub needs_key: bool,
}

/// Ce qui est signé dans un dépôt : InRelease (en clair), Release + Release.gpg, repomd.xml + .asc.
enum SignedIndex {
    Clear(String),
    Detached(Vec<u8>, Vec<u8>),
}

impl SignedIndex {
    fn verified_by(&self, ring: &Keyring) -> bool {
        match self {
            SignedIndex::Clear(t) => ring.verify_cleartext(t).is_ok(),
            SignedIndex::Detached(d, s) => ring.verify_detached(d, s).is_ok(),
        }
    }
    fn issuers(&self) -> Vec<String> {
        match self {
            SignedIndex::Clear(t) => crate::signature::issuers_cleartext(t),
            SignedIndex::Detached(_, s) => crate::signature::issuers_detached(s),
        }
    }
}

/// Serveurs de clés : la clé dont l'empreinte est celle de la signature.
pub fn keyserver_urls(issuer: &str) -> Vec<String> {
    let mut v = vec![format!("https://keyserver.ubuntu.com/pks/lookup?op=get&options=mr&search=0x{issuer}")];
    if issuer.len() == 40 {
        v.push(format!("https://keys.openpgp.org/vks/v1/by-fingerprint/{issuer}"));
    } else {
        v.push(format!("https://keys.openpgp.org/vks/v1/by-keyid/{issuer}"));
    }
    v
}

/// Noms habituels d'une clé posée à côté d'un dépôt, dans son dossier et dans ceux au-dessus
/// (« https://exemple.org/deb » → https://exemple.org/deb/gpg, https://exemple.org/key.asc…).
pub fn key_guesses(base: &str) -> Vec<String> {
    const NAMES: &[&str] = &["gpg", "gpg.key", "key.asc", "key.gpg", "KEY.gpg", "Release.key", "public.key", "pubkey.gpg", "repo.key", "signing.key"];
    let base = base.trim_end_matches('/');
    let root_end = base.find("://").map(|i| i + 3).and_then(|i| base[i..].find('/').map(|j| i + j)).unwrap_or(base.len());
    let mut dirs = vec![base.to_string()];
    let mut cur = base.to_string();
    while cur.len() > root_end && dirs.len() < 3 {
        match cur.rfind('/') {
            Some(i) if i >= root_end => {
                cur.truncate(i);
                dirs.push(cur.clone());
            }
            _ => break,
        }
    }
    if dirs.last().map(String::len) != Some(root_end) {
        dirs.push(base[..root_end].to_string());
    }
    dirs.iter().flat_map(|d| NAMES.iter().map(move |n| format!("{d}/{n}"))).collect()
}

/// Cherche la clé qui a signé `signed` : celle donnée par la source, sur un serveur de clés (par
/// l'empreinte de la signature), puis à côté du dépôt. Gardée seulement si elle vérifie la signature.
fn find_key(net: &Net, signed: &SignedIndex, given: Option<&str>, base: &str, extra: &[String]) -> Option<FoundKey> {
    let try_one = |url: &str, origin: &str| -> Option<FoundKey> {
        let bytes = if url.starts_with("https://") { net.try_get(url).ok().flatten()? } else { std::fs::read(url).ok()? };
        let ring = Keyring::parse(&bytes).ok()?;
        signed.verified_by(&ring).then(|| FoundKey { url: url.to_string(), origin: origin.to_string(), keys: ring.info() })
    };
    if let Some(k) = given.and_then(|g| try_one(g, "source")) {
        return Some(k);
    }
    for i in signed.issuers() {
        for u in keyserver_urls(&i) {
            if let Some(k) = try_one(&u, "keyserver") {
                return Some(k);
            }
        }
    }
    if let Some(k) = extra.iter().cloned().chain(key_guesses(base)).find_map(|u| try_one(&u, "site")) {
        return Some(k);
    }
    // Pages qui listent des fichiers (« https://packages.microsoft.com/keys/ ») : les clés qui y sont.
    key_listings(base).iter().filter_map(|page| net.try_get(page).ok().flatten().map(|b| (page.clone(), String::from_utf8_lossy(&b).into_owned()))).flat_map(|(page, html)| key_links(&html, &page)).take(30).find_map(|u| try_one(&u, "site"))
}

/// Pages où un éditeur range souvent ses clés : « /keys/ » à la racine du site et le dossier du dépôt.
pub fn key_listings(base: &str) -> Vec<String> {
    let base = base.trim_end_matches('/');
    let root_end = base.find("://").map(|i| i + 3).and_then(|i| base[i..].find('/').map(|j| i + j)).unwrap_or(base.len());
    let root = &base[..root_end];
    vec![format!("{root}/keys/"), format!("{base}/")]
}

/// Liens vers des fichiers de clés (.asc, .gpg, .key, .pub) d'une page, du même site seulement.
pub fn key_links(html: &str, page: &str) -> Vec<String> {
    let root_end = page.find("://").map(|i| i + 3).and_then(|i| page[i..].find('/').map(|j| i + j)).unwrap_or(page.len());
    let root = &page[..root_end];
    let mut out: Vec<String> = Vec::new();
    for part in html.split("href=").skip(1) {
        let q = part.chars().next().unwrap_or(' ');
        let link: String = if q == '"' || q == '\'' { part[1..].chars().take_while(|c| *c != q).collect() } else { part.chars().take_while(|c| !c.is_whitespace() && *c != '>').collect() };
        let low = link.to_ascii_lowercase();
        if !(low.ends_with(".asc") || low.ends_with(".gpg") || low.ends_with(".key") || low.ends_with(".pub")) {
            continue;
        }
        let url = if link.starts_with("https://") {
            link
        } else if link.starts_with('/') {
            format!("{root}{link}")
        } else if link.contains("://") {
            continue;
        } else {
            format!("{}/{}", page.trim_end_matches('/'), link.trim_start_matches("./"))
        };
        if url.starts_with(&format!("{root}/")) && !out.contains(&url) {
            out.push(url);
        }
    }
    out
}

/// Mots de ce qu'a donné l'utilisateur (adresse, ligne « deb … », fichier .repo) qui peuvent être le nom
/// du logiciel (« packages.microsoft.com/repos/code » → code ; « [code] name=VS Code » → code, vs).
fn name_hints(text: &str) -> Vec<String> {
    const COMMON: &[&str] = &[
        "https", "http", "www", "com", "org", "net", "io", "dev", "app", "repo", "repos", "repository", "deb", "debian", "ubuntu", "apt",
        "rpm", "rpms", "yum", "yumrepos", "dnf", "packages", "package", "pkg", "pkgs", "download", "downloads", "dl", "linux", "stable",
        "main", "dists", "x86_64", "amd64", "aarch64", "arm64", "noarch", "fedora", "el", "centos", "rhel", "opensuse", "suse", "latest",
        "release", "releases", "arch", "signed-by", "name", "baseurl", "enabled", "gpgcheck", "gpgkey", "repo_gpgcheck", "type", "types",
        "uris", "suites", "components", "trusted", "usr", "share", "keyrings", "etc", "gpg", "asc", "key", "basearch", "releasever",
    ];
    let mut v: Vec<String> = Vec::new();
    for w in text.split(|c: char| !(c.is_ascii_alphanumeric() || "_+-".contains(c))) {
        let w = w.trim_matches('-').to_ascii_lowercase();
        if w.len() > 1 && !COMMON.contains(&w.as_str()) && !w.chars().all(|c| c.is_ascii_digit()) && !v.contains(&w) {
            v.push(w);
        }
    }
    v
}

/// Paquet proposé parmi ceux du dépôt : le seul, celui qui porte un mot de `given` (l'adresse ou la
/// ligne donnée), le plus court qui en contient un, sinon le plus long dont le nom est dans un mot
/// (« vscode » → code).
pub fn suggest_package(packages: &[String], given: &str) -> Option<String> {
    if packages.len() == 1 {
        return packages.first().cloned();
    }
    let hints = name_hints(given);
    if let Some(p) = packages.iter().find(|p| hints.iter().any(|h| p.eq_ignore_ascii_case(h))) {
        return Some(p.clone());
    }
    let useful = |p: &&String| !["-dbg", "-dbgsym", "-dev", "-devel", "-doc", "-debuginfo", "-debugsource"].iter().any(|s| p.ends_with(s));
    let low = |p: &String| p.to_ascii_lowercase();
    if let Some(p) = packages.iter().filter(useful).filter(|p| hints.iter().any(|h| h.len() > 2 && low(p).contains(h.as_str()))).min_by_key(|p| p.len()) {
        return Some(p.clone());
    }
    packages.iter().filter(useful).filter(|p| p.len() > 2 && hints.iter().any(|h| h.contains(low(p).as_str()))).max_by_key(|p| p.len()).cloned()
}

fn order_packages(mut v: Vec<String>, suggested: Option<&str>) -> Vec<String> {
    v.sort();
    v.dedup();
    v.truncate(3000);
    if let Some(sp) = suggested {
        if let Some(i) = v.iter().position(|p| p == sp) {
            let p = v.remove(i);
            v.insert(0, p);
        }
    }
    v
}

/// Regarde une adresse : type de source, paquets du dépôt, paquet proposé et clé de l'éditeur (trouvée
/// et vérifiée). Rien n'est enregistré ni installé.
pub fn probe(input: &str, package: Option<&str>, net: &Net, sys: &SystemInfo) -> Result<Probe> {
    let detected = detect_source(input, package, net)?;
    let mut p = Probe { detected, packages: Vec::new(), suggested: None, key: None, needs_key: false };
    match p.detected.source.clone() {
        Source::Apt { base, suite, component, .. } => {
            let base = base.trim_end_matches('/').to_string();
            let flat = suite.ends_with('/');
            let dists = if flat { format!("{base}/{}", suite.trim_start_matches("./").trim_start_matches('/')) } else { format!("{base}/dists/{suite}/") };
            let dists = if dists.ends_with('/') { dists } else { format!("{dists}/") };
            let (signed, release) = match net.try_get(&format!("{dists}InRelease"))? {
                Some(b) => {
                    let t = String::from_utf8_lossy(&b).into_owned();
                    let text = pgp::composed::CleartextSignedMessage::from_string(&t).map(|(m, _)| m.signed_text()).unwrap_or_else(|_| t.clone());
                    (Some(SignedIndex::Clear(t)), text.replace("\r\n", "\n"))
                }
                None => {
                    let r = net.get(&format!("{dists}Release")).context("err.follow_no_packages")?;
                    let sig = net.try_get(&format!("{dists}Release.gpg"))?;
                    let text = String::from_utf8_lossy(&r).replace("\r\n", "\n");
                    (sig.map(|s| SignedIndex::Detached(r, s)), text)
                }
            };
            if let Some(signed) = &signed {
                p.key = find_key(net, signed, p.detected.key_url.as_deref(), &base, &[]);
            }
            p.needs_key = p.key.is_none();
            // Liste des paquets (pour choisir le logiciel) : celle de cette architecture.
            let hashes = release_hashes(&release);
            let darch = deb_arch(&sys.arch);
            let candidates: Vec<String> = if flat {
                vec!["Packages.xz".into(), "Packages.gz".into(), "Packages".into()]
            } else {
                ["Packages.xz", "Packages.gz", "Packages"].iter().map(|n| format!("{component}/binary-{darch}/{n}")).collect()
            };
            if let Some((rel, (sha, _))) = candidates.iter().find_map(|c| hashes.get(c).map(|h| (c.clone(), h.clone()))) {
                let data = net.get(&format!("{dists}{rel}"))?;
                if hex::encode(Sha256::digest(&data)) != sha {
                    bail!("err.follow_bad_hash");
                }
                let mut text = String::new();
                crate::compress::auto_decoder(&data[..])?.read_to_string(&mut text)?;
                let names: Vec<String> = crate::repos::parse_debian_packages(&text, &base).packages.into_iter().map(|x| x.name).collect();
                p.suggested = suggest_package(&order_packages(names.clone(), None), input);
                p.packages = order_packages(names, p.suggested.as_deref());
            }
        }
        Source::Github { repo } => {
            // Signature publiée à côté du fichier, ou de la liste d'empreintes : la clé qui l'a faite,
            // trouvée sur un serveur de clés (et vérifiée sur la liste d'empreintes, petite).
            if let Ok(r) = pick_github_asset(&github_release(net, &repo)?, &preferred_formats(sys), &sys.arch) {
                let small = r.extra.sums_url.as_ref().and_then(|u| net.try_get(u).ok().flatten());
                let sums_sig = r.extra.sums_sig_url.as_ref().and_then(|u| net.try_get(u).ok().flatten());
                let file_sig = r.extra.sig_url.as_ref().and_then(|u| net.try_get(u).ok().flatten());
                if let (Some(sums), Some(sig)) = (&small, &sums_sig) {
                    let signed = SignedIndex::Detached(sums.clone(), sig.clone());
                    p.key = find_key(net, &signed, None, &format!("https://github.com/{repo}"), &[]);
                } else if let Some(sig) = &file_sig {
                    for i in crate::signature::issuers_detached(sig) {
                        if let Some(k) = keyserver_urls(&i).into_iter().find_map(|u| {
                            let b = net.try_get(&u).ok().flatten()?;
                            let ring = Keyring::parse(&b).ok()?;
                            // Clé trouvée par l'empreinte de la signature (sous-clé possible) : la signature
                            // du fichier sera vérifiée au téléchargement.
                            Some(FoundKey { url: u.clone(), origin: "keyserver".into(), keys: ring.info() })
                        }) {
                            p.key = Some(k);
                            break;
                        }
                    }
                }
            }
        }
        Source::Rpm { base, .. } => {
            let base = base.trim_end_matches('/').to_string();
            let repomd = net.get(&format!("{base}/repodata/repomd.xml")).context("err.follow_no_packages")?;
            // Dépôt signé (repomd.xml.asc) : il faut la clé ; sinon, la clé reste facultative (paquets
            // signés un par un, vérifiés s'il y en a une).
            if let Some(sig) = net.try_get(&format!("{base}/repodata/repomd.xml.asc"))? {
                let signed = SignedIndex::Detached(repomd.clone(), sig);
                p.key = find_key(net, &signed, p.detected.key_url.as_deref(), &base, &[format!("{base}/repodata/repomd.xml.key")]);
                p.needs_key = p.key.is_none();
            } else if let Some(k) = p.detected.key_url.clone() {
                if let Some(Ok(ring)) = net.try_get(&k).ok().flatten().map(|b| Keyring::parse(&b)) {
                    p.key = Some(FoundKey { url: k, origin: "source".into(), keys: ring.info() });
                }
            }
            if let Some((href, sha)) = crate::repos::parse_repomd(&String::from_utf8_lossy(&repomd)) {
                let data = net.get(&format!("{base}/{href}"))?;
                if sha.is_some_and(|s| hex::encode(Sha256::digest(&data)) != s) {
                    bail!("err.follow_bad_hash");
                }
                let arches: Vec<String> = vec![sys.arch.clone(), "noarch".into()];
                let reader = std::io::BufReader::new(crate::compress::auto_decoder(&data[..])?);
                let names: Vec<String> = crate::repos::parse_rpm_primary_all(reader, &base, &arches)?.packages.into_iter().map(|x| x.name).collect();
                p.suggested = suggest_package(&order_packages(names.clone(), None), input);
                p.packages = order_packages(names, p.suggested.as_deref());
            }
        }
        _ => {}
    }
    Ok(p)
}

/// Un programme Electron indique dans son paquet où il cherche ses mises à jour
/// (`resources/app-update.yml`) : on peut le suivre à partir du paquet lui-même.
pub fn source_from_package(tree: &crate::tree::Tree) -> Option<Source> {
    let p = tree.entries.keys().find(|p| p.ends_with("/resources/app-update.yml"))?;
    let text = String::from_utf8_lossy(&tree.read(p).ok()?).into_owned();
    let val = |k: &str| text.lines().find_map(|l| l.strip_prefix(&format!("{k}:")).map(|v| v.trim().trim_matches(['"', '\'']).to_string()));
    match val("provider")?.as_str() {
        "generic" => {
            let url = val("url")?;
            if !url.starts_with("https://") {
                return None;
            }
            let channel = val("channel").unwrap_or_else(|| "latest".into());
            Some(Source::Feed { url: format!("{}/{channel}-linux.yml", url.trim_end_matches('/')) })
        }
        "github" => Some(Source::Github { repo: format!("{}/{}", val("owner")?, val("repo")?) }),
        _ => None,
    }
}

/* ------------------------------------------------------------------ dernière version */

/// Fichier latest-linux.yml d'electron-builder.
pub fn parse_feed(yml: &str, feed_url: &str) -> Result<Release> {
    let top = |k: &str| yml.lines().find_map(|l| l.strip_prefix(&format!("{k}:")).map(|v| v.trim().trim_matches(['"', '\'']).to_string()));
    let version = top("version").context("err.follow_bad_feed")?;
    // « path » (ancien) ou la première entrée de « files ».
    let first = |k: &str| {
        let mut in_files = false;
        for l in yml.lines() {
            if l.starts_with("files:") {
                in_files = true;
                continue;
            }
            if in_files {
                if !l.starts_with(' ') && !l.starts_with('-') {
                    break;
                }
                let t = l.trim().trim_start_matches("- ").trim();
                if let Some(v) = t.strip_prefix(&format!("{k}:")) {
                    return Some(v.trim().trim_matches(['"', '\'']).to_string());
                }
            }
        }
        None
    };
    let path = top("path").or_else(|| first("url")).context("err.follow_bad_feed")?;
    let sha512_b64 = top("sha512").or_else(|| first("sha512"));
    let sha512 = sha512_b64.and_then(|b| {
        use base64::Engine;
        base64::engine::general_purpose::STANDARD.decode(b.as_bytes()).ok().map(hex::encode)
    });
    let size = first("size").and_then(|s| s.parse().ok());
    let url = join_url(feed_url, &path);
    Ok(Release {
        extra: Default::default(),
        version,
        file_name: file_name_of(&url),
        guarantee: if sha512.is_some() { Guarantee::Checksum } else { Guarantee::Https },
        url,
        sha256: None,
        sha512,
        size,
        mark: None,
    })
}

/// Formats que cet ordinateur préfère, du meilleur au moins bon (le premier s'installe sans conversion).
pub fn preferred_formats(sys: &SystemInfo) -> Vec<Format> {
    use crate::model::Family;
    match sys.family {
        Some(Family::Debian) => vec![Format::Deb, Format::AppImage, Format::Rpm, Format::Arch, Format::Tar],
        Some(Family::Fedora) | Some(Family::Suse) => vec![Format::Rpm, Format::Deb, Format::AppImage, Format::Arch, Format::Tar],
        Some(Family::Arch) => vec![Format::Arch, Format::Deb, Format::Rpm, Format::AppImage, Format::Tar],
        _ => vec![Format::AppImage, Format::Deb, Format::Rpm, Format::Arch, Format::Tar],
    }
}

/// Format d'un fichier d'après son nom.
fn format_of_name(name: &str) -> Option<Format> {
    let n = name.to_lowercase();
    if n.ends_with(".deb") {
        Some(Format::Deb)
    } else if n.ends_with(".rpm") && !n.ends_with(".src.rpm") {
        Some(Format::Rpm)
    } else if n.contains(".pkg.tar.") {
        Some(Format::Arch)
    } else if n.ends_with(".appimage") {
        Some(Format::AppImage)
    } else if n.ends_with(".tar.gz") || n.ends_with(".tgz") || n.ends_with(".tar.xz") || n.ends_with(".tar.zst") || n.ends_with(".tar.bz2") {
        Some(Format::Tar)
    } else {
        None
    }
}

/// Noms d'architecture qu'on trouve dans les noms de fichiers.
fn arch_words(arch: &str) -> &'static [&'static str] {
    match arch {
        "x86_64" | "amd64" => &["x86_64", "x86-64", "amd64", "x64", "linux64"],
        "aarch64" | "arm64" => &["aarch64", "arm64", "armv8"],
        "armv7" | "armhf" | "armv7l" => &["armv7", "armhf", "armv7l", "arm32"],
        "i686" | "i386" => &["i386", "i686", "x86_32", "ia32", "linux32"],
        _ => &[],
    }
}

fn all_arch_words() -> Vec<&'static str> {
    ["x86_64", "aarch64", "armv7", "i686"].iter().flat_map(|a| arch_words(a).iter().copied()).collect()
}

/// Choisit, parmi les fichiers d'une version publiée sur GitHub, celui qui convient à cet ordinateur.
pub fn pick_github_asset(json: &serde_json::Value, prefer: &[Format], arch: &str) -> Result<Release> {
    let tag = json["tag_name"].as_str().context("err.follow_no_release")?;
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    let mine = arch_words(arch);
    let others: Vec<&str> = all_arch_words().into_iter().filter(|w| !mine.contains(w)).collect();
    let mut best: Option<(usize, usize, &serde_json::Value)> = None;
    for a in json["assets"].as_array().into_iter().flatten() {
        let name = a["name"].as_str().unwrap_or("");
        let low = name.to_lowercase();
        if ["windows", "win32", "win64", "darwin", "macos", "-mac", "_mac", ".exe", ".msi", ".dmg", ".sig", ".asc", ".sha256", ".blockmap", ".zsync"].iter().any(|w| low.contains(w)) {
            continue;
        }
        let Some(fmt) = format_of_name(name) else { continue };
        let Some(rank) = prefer.iter().position(|f| *f == fmt) else { continue };
        let words = |list: &[&str]| list.iter().any(|w| low.contains(w));
        let arch_rank = if words(mine) {
            0
        } else if words(&others) || low.contains("arm") {
            continue;
        } else {
            2
        };
        // Variante « musl » : son paquet .deb porte une architecture que dpkg refuse
        // (« musl-linux-amd64 ») ; elle ne sert que s'il n'y a rien d'autre.
        let arch_rank = if low.contains("musl") { arch_rank + 1 } else { arch_rank };
        if best.as_ref().is_none_or(|(r, ar, _)| (rank, arch_rank) < (*r, *ar)) {
            best = Some((rank, arch_rank, a));
        }
    }
    let (_, _, a) = best.context("err.follow_no_asset")?;
    let sha256 = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(str::to_string);
    let assets = json["assets"].as_array().cloned().unwrap_or_default();
    Ok(Release {
        extra: companions_of(&assets, a["name"].as_str().unwrap_or("")),
        version,
        url: a["browser_download_url"].as_str().unwrap_or("").to_string(),
        file_name: a["name"].as_str().unwrap_or("").to_string(),
        guarantee: if sha256.is_some() { Guarantee::Checksum } else { Guarantee::Https },
        sha256,
        sha512: None,
        size: a["size"].as_u64(),
        mark: None,
    })
}

/// Dernière version d'un projet GitHub : par l'API, ou, si GitHub la refuse (limite de 60 demandes
/// par heure sans compte), par les pages du site.
pub fn github_release(net: &Net, repo: &str) -> Result<serde_json::Value> {
    let api_err = match net.try_get(&format!("https://api.github.com/repos/{repo}/releases/latest")) {
        Ok(Some(b)) => return Ok(serde_json::from_slice(&b)?),
        Ok(None) => bail!("err.follow_no_release"),
        // Limite de l'API atteinte (403, 429), ou API injoignable alors que le site répond : pages du site.
        Err(e) => e,
    };
    crate::vlog!("suivi", "API de GitHub refusée ({api_err:#}) : lecture des pages du site");
    let (_, _, _, final_url) = net.head(&format!("https://github.com/{repo}/releases/latest")).map_err(|_| api_err)?;
    let tag = final_url.rsplit_once("/releases/tag/").map(|(_, t)| t.to_string()).context("err.follow_no_release")?;
    let html = String::from_utf8_lossy(&net.get(&format!("https://github.com/{repo}/releases/expanded_assets/{tag}"))?).into_owned();
    Ok(serde_json::json!({ "tag_name": percent_decode(&tag), "assets": parse_expanded_assets(&html, repo) }))
}

/// Fichiers d'une version, lus dans la page « expanded_assets » de GitHub (nom, adresse, empreinte).
pub fn parse_expanded_assets(html: &str, repo: &str) -> Vec<serde_json::Value> {
    let needle = format!("href=\"/{repo}/releases/download/");
    let mut out = Vec::new();
    for chunk in html.split("<li") {
        let Some(i) = chunk.find(&needle) else { continue };
        let start = i + 6;
        let Some(len) = chunk[start..].find('"') else { continue };
        let path = &chunk[start..start + len];
        let name = percent_decode(path.rsplit('/').next().unwrap_or(""));
        let digest = chunk.find("sha256:").map(|j| &chunk[j + 7..]).map(|h| h.chars().take_while(|c| c.is_ascii_hexdigit()).collect::<String>()).filter(|h| h.len() == 64);
        let mut a = serde_json::json!({ "name": name, "browser_download_url": format!("https://github.com{path}") });
        if let Some(d) = digest {
            a["digest"] = serde_json::Value::String(format!("sha256:{d}"));
        }
        out.push(a);
    }
    out
}

/// Architecture au sens de Debian.
fn deb_arch(arch: &str) -> &str {
    match arch {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        "armv7" | "armv7l" => "armhf",
        "i686" | "i586" | "i386" => "i386",
        a => a,
    }
}

/// Sections « SHA256: » d'un fichier Release : chemin → (empreinte, taille).
pub fn release_hashes(release: &str) -> std::collections::HashMap<String, (String, u64)> {
    let mut m = std::collections::HashMap::new();
    let mut inside = false;
    for l in release.lines() {
        if !l.starts_with(' ') {
            inside = l.trim_end() == "SHA256:";
            continue;
        }
        if inside {
            let w: Vec<&str> = l.split_whitespace().collect();
            if w.len() == 3 {
                m.insert(w[2].to_string(), (w[0].to_lowercase(), w[1].parse().unwrap_or(0)));
            }
        }
    }
    m
}

fn apt_latest(net: &Net, base: &str, suite: &str, component: &str, package: &str, ring: Option<&Keyring>, arch: &str) -> Result<Release> {
    let Some(ring) = ring else { bail!("err.follow_need_key") };
    let flat = suite.ends_with('/');
    let dists = if flat { format!("{base}/{}", suite.trim_start_matches("./").trim_start_matches('/')) } else { format!("{base}/dists/{suite}/") };
    let dists = if dists.ends_with('/') { dists } else { format!("{dists}/") };
    // InRelease (signé en clair), sinon Release + Release.gpg.
    let (release, fp) = match net.try_get(&format!("{dists}InRelease"))? {
        Some(b) => ring.verify_cleartext(&String::from_utf8_lossy(&b))?,
        None => {
            let r = net.get(&format!("{dists}Release"))?;
            let s = net.get(&format!("{dists}Release.gpg"))?;
            let fp = ring.verify_detached(&r, &s)?;
            (String::from_utf8_lossy(&r).replace("\r\n", "\n"), fp)
        }
    };
    let hashes = release_hashes(&release);
    let darch = deb_arch(arch);
    let candidates: Vec<String> = if flat {
        vec!["Packages.xz".into(), "Packages.gz".into(), "Packages".into()]
    } else {
        ["Packages.xz", "Packages.gz", "Packages"].iter().map(|n| format!("{component}/binary-{darch}/{n}")).collect()
    };
    let Some((rel, (sha, _))) = candidates.iter().find_map(|c| hashes.get(c).map(|h| (c.clone(), h.clone()))) else {
        bail!("err.follow_no_packages");
    };
    let data = net.get(&format!("{dists}{rel}"))?;
    if hex::encode(Sha256::digest(&data)) != sha {
        bail!("err.follow_bad_hash");
    }
    let mut text = String::new();
    crate::compress::auto_decoder(&data[..])?.read_to_string(&mut text)?;
    let pool = if flat { dists.trim_end_matches('/').to_string() } else { base.to_string() };
    let idx = crate::repos::parse_debian_packages(&text, &pool);
    let best = idx.packages.iter().filter(|p| p.name == package).max_by(|a, b| version_cmp(&a.version, &b.version)).context("err.follow_no_package")?;
    Ok(Release {
        extra: Default::default(),
        version: best.version.clone(),
        file_name: file_name_of(&best.url),
        url: best.url.clone(),
        // L'empreinte vient de la liste des paquets, elle-même garantie par la signature.
        guarantee: if best.sha256.is_some() { Guarantee::Signed { signer: ring.user(&fp), fingerprint: fp } } else { Guarantee::Https },
        sha256: best.sha256.clone(),
        sha512: None,
        size: Some(best.size).filter(|s| *s > 0),
        mark: None,
    })
}

fn rpm_latest(net: &Net, base: &str, package: &str, ring: Option<&Keyring>, arch: &str) -> Result<Release> {
    let repomd = net.get(&format!("{base}/repodata/repomd.xml"))?;
    // Signature de repomd.xml : la liste des paquets, et donc leurs empreintes, viennent de l'éditeur.
    let fp = match (ring, net.try_get(&format!("{base}/repodata/repomd.xml.asc"))?) {
        (Some(r), Some(sig)) => Some(r.verify_detached(&repomd, &sig)?),
        _ => None,
    };
    let (href, sha) = crate::repos::parse_repomd(&String::from_utf8_lossy(&repomd)).context("err.follow_no_packages")?;
    let data = net.get(&format!("{base}/{href}"))?;
    if let Some(s) = sha {
        if hex::encode(Sha256::digest(&data)) != s {
            bail!("err.follow_bad_hash");
        }
    }
    let arches: Vec<String> = vec![arch.to_string(), "noarch".into()];
    let reader = std::io::BufReader::new(crate::compress::auto_decoder(&data[..])?);
    let idx = crate::repos::parse_rpm_primary_named(reader, base, &arches, package)?;
    let best = idx.packages.iter().filter(|p| p.name == package).max_by(|a, b| version_cmp(&a.version, &b.version)).context("err.follow_no_package")?;
    let guarantee = match (fp, &best.sha256) {
        (Some(fingerprint), Some(_)) => Guarantee::Signed { signer: ring.map(|r| r.user(&fingerprint)).unwrap_or_default(), fingerprint },
        (None, Some(_)) => Guarantee::Checksum,
        _ => Guarantee::Https,
    };
    Ok(Release {
        extra: Default::default(),
        version: best.version.clone(),
        file_name: file_name_of(&best.url),
        url: best.url.clone(),
        guarantee,
        sha256: best.sha256.clone(),
        sha512: None,
        size: Some(best.size).filter(|s| *s > 0),
        mark: None,
    })
}

/// Cherche la dernière version chez l'éditeur.
pub fn latest(net: &Net, f: &Followed, sys: &SystemInfo) -> Result<Release> {
    let ring = keyring(f)?;
    let mut r = latest_unchecked(net, f, sys, ring.as_ref())?;
    // Liste d'empreintes publiée à côté (SHA256SUMS…) : l'empreinte du fichier ; et si cette liste est
    // signée et que la clé de l'éditeur est connue, la signature est vérifiée.
    if let Some(sums_url) = r.extra.sums_url.clone() {
        if let Ok(Some(sums)) = net.try_get(&sums_url) {
            if let Some(h) = sha256_in_sums(&String::from_utf8_lossy(&sums), &r.file_name) {
                if r.sha256.as_ref().is_some_and(|x| !x.eq_ignore_ascii_case(&h)) {
                    bail!("err.follow_bad_hash");
                }
                r.sha256 = Some(h);
                if matches!(r.guarantee, Guarantee::Https) {
                    r.guarantee = Guarantee::Checksum;
                }
                if let (Some(ring), Some(sig_url)) = (&ring, &r.extra.sums_sig_url) {
                    if let Some(sig) = net.try_get(sig_url)? {
                        let fp = ring.verify_detached(&sums, &sig).map_err(|_| anyhow::anyhow!("err.follow_bad_signature"))?;
                        crate::vlog!("suivi", "liste d'empreintes signée : {fp}");
                        r.guarantee = Guarantee::Signed { signer: ring.user(&fp), fingerprint: fp };
                    }
                }
            }
        }
    }
    // Paquet .rpm, clé de l'éditeur, et rien d'autre ne le signe (dépôt sans repomd.xml.asc, lien,
    // projet GitHub…) : on lit seulement l'en-tête du paquet, dont la signature couvre l'empreinte du
    // contenu. Le paquet entier est revérifié au téléchargement.
    if let Some(ring) = &ring {
        if r.file_name.to_lowercase().ends_with(".rpm") && !matches!(r.guarantee, Guarantee::Signed { .. }) {
            let info = crate::rpm::read_signature(&mut net.open(&r.url)?, ring)?;
            if !info.signed {
                bail!("err.follow_rpm_unsigned");
            }
            if let Some(fp) = info.header_signed_by {
                r.guarantee = Guarantee::Signed { signer: ring.user(&fp), fingerprint: fp };
            }
        }
    }
    Ok(r)
}

fn latest_unchecked(net: &Net, f: &Followed, sys: &SystemInfo, ring: Option<&Keyring>) -> Result<Release> {
    match &f.source {
        Source::Apt { base, suite, component, package } => apt_latest(net, base.trim_end_matches('/'), suite, component, package, ring, &sys.arch),
        Source::Rpm { base, package } => rpm_latest(net, base.trim_end_matches('/'), package, ring, &sys.arch),
        Source::Feed { url } => {
            let yml = String::from_utf8_lossy(&net.get(url)?).into_owned();
            parse_feed(&yml, url)
        }
        Source::Github { repo } => pick_github_asset(&github_release(net, repo)?, &preferred_formats(sys), &sys.arch),
        Source::Code { url } => {
            let (tag, archive, name) = crate::sourcefetch::latest(url, net)?;
            Ok(Release {
        extra: Default::default(),
                version: crate::sourcefetch::version_of_tag(&tag),
                file_name: format!("{name}-{}.tar.gz", crate::sourcefetch::version_of_tag(&tag)),
                url: archive,
                sha256: None,
                sha512: None,
                size: None,
                guarantee: Guarantee::Https,
                mark: Some(tag),
            })
        }
        Source::Url { url } => {
            let (mark, name, size, final_url) = net.head(url)?;
            Ok(Release {
        extra: Default::default(), version: String::new(), url: final_url, file_name: name, sha256: None, sha512: None, size, guarantee: Guarantee::Https, mark })
        }
    }
}

/// Vérifie un logiciel suivi : met à jour `latest`, `checked` et `error`. Retourne vrai si une
/// nouvelle version attend.
pub fn check(net: &Net, f: &mut Followed, sys: &SystemInfo) -> bool {
    f.checked = Some(now());
    match latest(net, f, sys) {
        Ok(r) => {
            f.latest = Some(r);
            f.error = None;
        }
        Err(e) => f.error = Some(format!("{e:#}")),
    }
    f.update_available()
}

/* ------------------------------------------------------------------ téléchargement et installation */

/// Dossier des téléchargements d'un logiciel suivi.
fn cache_dir(id: &str) -> PathBuf {
    crate::deps::cache_dir().unwrap_or_else(|| std::env::temp_dir().join("tamga-cache")).join("suivi").join(id)
}

/// Télécharge la version `r` et vérifie son empreinte. Retourne le fichier.
/// Télécharge une version et la vérifie : empreintes publiées et, pour un .rpm avec la clé de l'éditeur,
/// la signature du paquet lui-même. Retourne le fichier et ce qui le garantit.
pub fn fetch(net: &Net, f: &Followed, r: &Release, progress: &dyn Fn(u64, Option<u64>)) -> Result<(PathBuf, Guarantee)> {
    let id = &f.id;
    let dir = cache_dir(id);
    // Les anciennes versions téléchargées ne servent plus.
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir)?;
    // Nom de fichier sans chemin ni caractère gênant.
    let name: String = r.file_name.chars().map(|c| if c == '/' || c == '\\' || c.is_control() { '_' } else { c }).collect();
    let name = name.trim_start_matches('.').to_string();
    let dest = dir.join(if name.is_empty() { "telechargement".to_string() } else { name });
    let (sha256, sha512, size) = net.download(&r.url, &dest, progress)?;
    let bad = r.sha256.as_ref().is_some_and(|h| !h.eq_ignore_ascii_case(&sha256)) || r.sha512.as_ref().is_some_and(|h| !h.eq_ignore_ascii_case(&sha512)) || r.size.is_some_and(|s| s != size && r.sha256.is_none() && r.sha512.is_none());
    if bad {
        let _ = std::fs::remove_file(&dest);
        bail!("err.follow_bad_hash");
    }
    crate::vlog!("suivi", "{} : {} octets, SHA-256 {sha256}", dest.display(), size);
    let mut guarantee = r.guarantee.clone();
    let ring_opt = keyring(f)?;
    // Signature publiée à côté du fichier (« fichier.asc ») et clé de l'éditeur connue : vérifiée.
    if let (Some(ring), Some(sig_url)) = (&ring_opt, &r.extra.sig_url) {
        if !matches!(guarantee, Guarantee::Signed { .. }) {
            let sig = net.get(sig_url)?;
            let d2 = dest.clone();
            match ring.verify_detached_stream(&sig, &move || Ok(Box::new(std::fs::File::open(&d2)?) as Box<dyn Read>)) {
                Ok(fp) => {
                    crate::vlog!("suivi", "signature du fichier vérifiée : {fp}");
                    guarantee = Guarantee::Signed { signer: ring.user(&fp), fingerprint: fp };
                }
                Err(_) => {
                    let _ = std::fs::remove_file(&dest);
                    bail!("err.follow_bad_signature");
                }
            }
        }
    }
    if let Some(ring) = ring_opt {
        let mut magic = [0u8; 4];
        let is_rpm = std::fs::File::open(&dest).and_then(|mut x| x.read_exact(&mut magic)).is_ok() && magic == [0xed, 0xab, 0xee, 0xdb];
        if is_rpm {
            match crate::rpm::verify_signature(&dest, &ring) {
                Ok(Some(fp)) => {
                    crate::vlog!("suivi", "signature du paquet vérifiée : {fp}");
                    guarantee = Guarantee::Signed { signer: ring.user(&fp), fingerprint: fp };
                }
                // Non signé : accepté seulement si la liste des paquets, elle, était signée.
                Ok(None) if matches!(r.guarantee, Guarantee::Signed { .. }) => {}
                Ok(None) => {
                    let _ = std::fs::remove_file(&dest);
                    bail!("err.follow_rpm_unsigned");
                }
                Err(e) => {
                    let _ = std::fs::remove_file(&dest);
                    return Err(e);
                }
            }
        }
    }
    Ok((dest, guarantee))
}

/// Télécharge la dernière version, la vérifie, la convertit pour cet ordinateur s'il le faut et
/// l'installe. `say(clé, détail)` : étapes (« follow.download », « multi.converting »…) ;
/// `on_line` : lignes affichées par l'installation. En cas de réussite, `f.installed` est mis à jour.
pub fn install_latest(net: &Net, f: &mut Followed, sys: &SystemInfo, elevation: crate::install::Elevation, say: &(dyn Fn(&str, &str) + Sync), on_line: impl FnMut(String) + Send + 'static) -> Result<String> {
    let r = match &f.latest {
        Some(r) => r.clone(),
        None => latest(net, f, sys)?,
    };
    // Code source : téléchargé à cette version, fabriqué et installé (un seul mot de passe).
    if let Source::Code { url } = &f.source {
        say("follow.download", url);
        let fetched = crate::sourcefetch::fetch_at(url, r.mark.as_deref(), net, &|k, d| say(k, d))?;
        let mut g = crate::capture::guess(&fetched.dir)?;
        if !r.version.is_empty() {
            g.version = r.version.clone();
        }
        let lines = std::sync::Mutex::new(on_line);
        let done = crate::capture::install_from_source(&g, &Default::default(), sys, elevation, &|k, d| say(k, d), &|l| {
            if let Ok(mut f) = lines.lock() {
                (*f)(l);
            }
        })?;
        f.installed = Some(if r.version.is_empty() { done.version.clone() } else { r.version.clone() });
        f.installed_mark = r.mark.clone();
        f.latest = Some(r);
        return Ok(done.command);
    }
    say("follow.download", &r.url);
    let (file, guarantee) = fetch(net, f, &r, &|done, total| {
        let d = match total {
            Some(t) if t > 0 => format!("{} / {} ({} %)", crate::journal::size(done), crate::journal::size(t), done * 100 / t),
            _ => crate::journal::size(done),
        };
        say("follow.progress", &d);
    })?;
    let g = crate::multi::gather(std::slice::from_ref(&file), sys)?;
    let Some(target) = g.target else { bail!("err.install_not_here") };
    if g.items.is_empty() {
        bail!("err.multi_none");
    }
    let version = g.items[0].version.clone();
    let files = crate::multi::prepare(&g, sys, say)?;
    let mut plan = crate::install::plan_many(target, &files, sys, elevation)?;
    if matches!(guarantee, Guarantee::Signed { .. }) {
        crate::install::trust_verified(&mut plan);
    }
    say("follow.install", &plan.display);
    let code = crate::install::run(&plan, on_line)?;
    if code != 0 {
        bail!("l'installation a échoué / installation failed (code {code})");
    }
    f.installed = Some(if r.version.is_empty() { version } else { r.version.clone() });
    f.installed_mark = r.mark.clone();
    f.latest = Some(Release { guarantee, ..r });
    Ok(plan.display)
}

/* ------------------------------------------------------------------ vérification en arrière-plan */

/// Notification du bureau (notify-send, ou directement par D-Bus). Sans effet si rien ne marche.
pub fn notify(title: &str, body: &str) {
    let run = |cmd: &str, args: &[&str]| std::process::Command::new(cmd).args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    if run("notify-send", &["--app-name=TAMGA", "--icon=tamga", title, body]) {
        return;
    }
    let _ = run(
        "gdbus",
        &["call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications", "--method", "org.freedesktop.Notifications.Notify", "TAMGA", "0", "tamga", title, body, "[]", "{}", "-1"],
    );
}

/// Programme à lancer pour la vérification en arrière-plan : l'AppImage si TAMGA en est une,
/// sinon ce programme-ci.
fn self_program() -> Option<PathBuf> {
    if let Some(a) = std::env::var_os("APPIMAGE") {
        return Some(PathBuf::from(a));
    }
    std::env::current_exe().ok()
}

const UNIT: &str = "tamga-suivi";

/// Vérification régulière en arrière-plan (minuteur systemd de l'utilisateur : 10 minutes après le
/// démarrage puis toutes les 12 heures ; sinon, à l'ouverture de la session). `on` : l'activer ou la
/// retirer. Retourne le moyen utilisé (« systemd », « autostart » ou « aucun »).
pub fn schedule(on: bool) -> Result<String> {
    let Some(cfg) = dirs::config_dir() else { bail!("pas de dossier de configuration / no config folder") };
    let units = cfg.join("systemd").join("user");
    let autostart = cfg.join("autostart").join(format!("{UNIT}.desktop"));
    let systemctl = |args: &[&str]| std::process::Command::new("systemctl").arg("--user").args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    if !on {
        let _ = systemctl(&["disable", "--now", &format!("{UNIT}.timer")]);
        let _ = std::fs::remove_file(units.join(format!("{UNIT}.timer")));
        let _ = std::fs::remove_file(units.join(format!("{UNIT}.service")));
        let _ = std::fs::remove_file(&autostart);
        let _ = systemctl(&["daemon-reload"]);
        return Ok("aucun".into());
    }
    let exe = self_program().context("programme introuvable / program not found")?;
    let q = |p: &Path| format!("\"{}\"", p.display().to_string().replace('\\', "\\\\").replace('"', "\\\""));
    std::fs::create_dir_all(&units)?;
    std::fs::write(
        units.join(format!("{UNIT}.service")),
        format!("[Unit]\nDescription=TAMGA : nouvelles versions des logiciels suivis\nAfter=network-online.target\n\n[Service]\nType=oneshot\nExecStart={} suivre verifier --notifier\n", q(&exe)),
    )?;
    std::fs::write(
        units.join(format!("{UNIT}.timer")),
        "[Unit]\nDescription=TAMGA : vérification des logiciels suivis\n\n[Timer]\nOnBootSec=10min\nOnUnitActiveSec=12h\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n",
    )?;
    if systemctl(&["daemon-reload"]) && systemctl(&["enable", "--now", &format!("{UNIT}.timer")]) {
        let _ = std::fs::remove_file(&autostart);
        return Ok("systemd".into());
    }
    // Pas de systemd pour l'utilisateur : vérification à l'ouverture de la session.
    std::fs::create_dir_all(autostart.parent().unwrap())?;
    std::fs::write(
        &autostart,
        format!("[Desktop Entry]\nType=Application\nName=TAMGA (logiciels suivis)\nExec={} suivre verifier --notifier\nNoDisplay=true\nX-GNOME-Autostart-Delay=600\n", q(&exe)),
    )?;
    Ok("autostart".into())
}

/// La vérification en arrière-plan est-elle en place ?
pub fn scheduled() -> bool {
    dirs::config_dir().is_some_and(|c| c.join("systemd/user").join(format!("{UNIT}.timer")).exists() || c.join("autostart").join(format!("{UNIT}.desktop")).exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        use Ordering::*;
        for (a, b, o) in [
            ("1.10", "1.9", Greater),
            ("1.0~rc1", "1.0", Less),
            ("1:1.0", "2.0", Greater),
            ("2.0-1", "2.0-2", Less),
            ("0.0.211", "0.0.99", Greater),
            ("v1.2.3", "1.2.3", Equal),
            ("1.2.3a", "1.2.3", Greater),
            ("1.0+dfsg", "1.0", Greater),
            ("10.0.0-1.fc45", "9.9.9-1.fc45", Greater),
        ] {
            assert_eq!(version_cmp(a, b), o, "{a} / {b}");
        }
    }

    #[test]
    fn feed() {
        let y = "version: 0.0.212\nfiles:\n  - url: Freebuff-0_0_212-linux-amd64.deb\n    sha512: aGk=\n    size: 170950454\npath: Freebuff-0_0_212-linux-amd64.deb\nsha512: aGk=\nreleaseDate: '2026-12-10T10:00:00.000Z'\n";
        let r = parse_feed(y, "https://freebuff.com/api/desktop/updates/linux-x64-deb/latest-linux.yml").unwrap();
        assert_eq!(r.version, "0.0.212");
        assert_eq!(r.url, "https://freebuff.com/api/desktop/updates/linux-x64-deb/Freebuff-0_0_212-linux-amd64.deb");
        assert_eq!(r.sha512.as_deref(), Some("6869"));
        assert_eq!(r.size, Some(170950454));
        assert_eq!(r.guarantee, Guarantee::Checksum);
        assert_eq!(name_part(&r.file_name), "Freebuff");
        assert_eq!(make_id("Freebuff"), "freebuff");
    }

    #[test]
    fn github() {
        let j: serde_json::Value = serde_json::from_str(
            r#"{"tag_name":"v2.4.1","assets":[
            {"name":"app-2.4.1-arm64.AppImage","browser_download_url":"https://x/a1","size":1},
            {"name":"app-2.4.1-x86_64.AppImage","browser_download_url":"https://x/a2","size":2},
            {"name":"app_2.4.1_amd64.deb","browser_download_url":"https://x/d","size":3,"digest":"sha256:abcd"},
            {"name":"app-2.4.1.x86_64.rpm","browser_download_url":"https://x/r","size":4},
            {"name":"app-2.4.1-setup.exe","browser_download_url":"https://x/e","size":5},
            {"name":"app_2.4.1_arm64.deb","browser_download_url":"https://x/d2","size":6},
            {"name":"app-musl_2.4.1_musl-linux-amd64.deb","browser_download_url":"https://x/dm","size":7}]}"#,
        )
        .unwrap();
        let r = pick_github_asset(&j, &[Format::Rpm, Format::Deb, Format::AppImage], "x86_64").unwrap();
        assert_eq!((r.version.as_str(), r.url.as_str()), ("2.4.1", "https://x/r"));
        let r = pick_github_asset(&j, &[Format::Deb, Format::AppImage], "x86_64").unwrap();
        assert_eq!((r.url.as_str(), r.sha256.as_deref(), &r.guarantee), ("https://x/d", Some("abcd"), &Guarantee::Checksum));
        let r = pick_github_asset(&j, &[Format::AppImage], "aarch64").unwrap();
        assert_eq!(r.url, "https://x/a1");
        assert!(pick_github_asset(&j, &[Format::Arch], "x86_64").is_err());
    }

    #[test]
    fn github_pages() {
        let html = r#"<ul><li class="Box-row"><a href="/o/app/releases/download/v1.0/app_1.0_amd64.deb" rel="nofollow"><span>app_1.0_amd64.deb</span></a>
            <span class="Truncate-text">sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef</span></li>
            <li class="Box-row"><a href="/o/app/releases/download/v1.0/app-1.0.x86_64.rpm">app-1.0.x86_64.rpm</a></li>
            <li><a href="/o/app/archive/refs/tags/v1.0.zip">Source code</a></li></ul>"#;
        let a = parse_expanded_assets(html, "o/app");
        assert_eq!(a.len(), 2);
        assert_eq!(a[0]["name"], "app_1.0_amd64.deb");
        assert_eq!(a[0]["browser_download_url"], "https://github.com/o/app/releases/download/v1.0/app_1.0_amd64.deb");
        assert_eq!(a[0]["digest"], "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef");
        assert!(a[1].get("digest").is_none());
        let r = pick_github_asset(&serde_json::json!({"tag_name": "v1.0", "assets": a}), &[Format::Deb], "x86_64").unwrap();
        assert_eq!(r.guarantee, Guarantee::Checksum);
    }

    #[test]
    fn apt_lines() {
        assert_eq!(
            parse_apt_source("deb [arch=amd64 signed-by=/usr/share/keyrings/x.gpg] https://repo.example.com/apt/ stable main"),
            Some(("https://repo.example.com/apt".into(), "stable".into(), "main".into()))
        );
        assert_eq!(parse_apt_source("deb https://dl.example.org/linux ./"), Some(("https://dl.example.org/linux".into(), "./".into(), "".into())));
        assert_eq!(apt_signed_by("deb [arch=amd64 signed-by=/usr/share/keyrings/x.gpg] https://repo.example.com/apt/ stable main").as_deref(), Some("/usr/share/keyrings/x.gpg"));
        assert_eq!(apt_signed_by("Types: deb\nURIs: https://p.example.com\nSuites: stable\nSigned-By: /etc/apt/keyrings/p.asc\n").as_deref(), Some("/etc/apt/keyrings/p.asc"));
        assert_eq!(apt_signed_by("deb [signed-by=BC528686B50D79E339D3721CEB3E94ADBE1229CF] https://x.example.com stable main"), None);
        assert_eq!(apt_signed_by("deb https://x.example.com stable main"), None);
        assert_eq!(
            parse_apt_source("Types: deb\nURIs: https://packages.example.com/repo\nSuites: stable\nComponents: main\nSigned-By: /x.gpg\n"),
            Some(("https://packages.example.com/repo".into(), "stable".into(), "main".into()))
        );
        let rel = "Origin: X\nSHA256:\n 0a1b 1234 main/binary-amd64/Packages.xz\n 0c0d 99 main/binary-amd64/Packages\nMD5Sum:\n ff 1 main/binary-amd64/Packages.xz\n";
        let h = release_hashes(rel);
        assert_eq!(h.get("main/binary-amd64/Packages.xz"), Some(&("0a1b".to_string(), 1234)));
    }

    #[test]
    fn repo_file() {
        let d = detect_repo_file("[code]\nname=Visual Studio Code\nbaseurl=https://packages.microsoft.com/yumrepos/vscode\nenabled=1\ngpgcheck=1\ngpgkey=https://packages.microsoft.com/keys/microsoft.asc\n", Some("code".into())).unwrap();
        assert_eq!(d.source, Source::Rpm { base: "https://packages.microsoft.com/yumrepos/vscode".into(), package: "code".into() });
        assert_eq!(d.key_url.as_deref(), Some("https://packages.microsoft.com/keys/microsoft.asc"));
        assert_eq!(d.id, "code");
    }

    #[test]
    fn urls() {
        assert_eq!(join_url("https://a.com/x/y/latest-linux.yml", "f.deb"), "https://a.com/x/y/f.deb");
        assert_eq!(join_url("https://a.com/x/y/latest-linux.yml", "/z/f.deb"), "https://a.com/z/f.deb");
        assert_eq!(file_name_of("https://a.com/d/My%20App_1.0.deb?x=1"), "My App_1.0.deb");
        assert_eq!(name_part("code-1.96.0-1733888194.el8.x86_64.rpm"), "code");
    }

    #[test]
    fn update_available() {
        let mut f = Followed { id: "x".into(), source: Source::Feed { url: "https://x/l.yml".into() }, key: false, installed: Some("1.0".into()), installed_mark: None, latest: None, checked: None, error: None, system: None };
        assert!(!f.update_available());
        f.latest = Some(Release { extra: Default::default(), version: "1.1".into(), url: String::new(), file_name: String::new(), sha256: None, sha512: None, size: None, guarantee: Guarantee::Https, mark: None });
        assert!(f.update_available());
        f.installed = Some("1.1".into());
        assert!(!f.update_available());
    }

    #[test]
    fn probe_helpers() {
        let g = key_guesses("https://packages.example.org/repos/code");
        assert!(g.contains(&"https://packages.example.org/repos/code/gpg".to_string()));
        assert!(g.contains(&"https://packages.example.org/repos/key.asc".to_string()));
        assert!(g.contains(&"https://packages.example.org/KEY.gpg".to_string()));
        assert!(g.iter().all(|u| u.starts_with("https://packages.example.org/")));
        assert_eq!(key_guesses("https://deb.example.org").first().map(String::as_str), Some("https://deb.example.org/gpg"));
        let k = keyserver_urls("BC528686B50D79E339D3721CEB3E94ADBE1229CF");
        assert!(k[0].starts_with("https://keyserver.ubuntu.com/") && k[1].contains("by-fingerprint"));
        let pk = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        assert_eq!(suggest_package(&pk(&["code", "code-exploration", "code-insiders"]), "https://packages.microsoft.com/repos/code").as_deref(), Some("code"));
        assert_eq!(suggest_package(&pk(&["brave-browser", "brave-browser-dbgsym", "brave-keyring"]), "https://brave-browser-apt-release.s3.brave.com").as_deref(), Some("brave-browser"));
        assert_eq!(suggest_package(&pk(&["seul"]), "https://x.org/deb").as_deref(), Some("seul"));
        let repo = "[code]\nname=VS Code\nbaseurl=https://packages.microsoft.com/yumrepos/vscode\n";
        assert_eq!(suggest_package(&pk(&["code", "code-exploration", "code-insiders"]), repo).as_deref(), Some("code"));
        assert_eq!(suggest_package(&pk(&["code", "code-insiders"]), "https://packages.microsoft.com/yumrepos/vscode").as_deref(), Some("code"));
        assert_eq!(suggest_package(&pk(&["code", "code-insiders"]), "deb [arch=amd64 signed-by=/usr/share/keyrings/microsoft.gpg] https://packages.microsoft.com/repos/code stable main").as_deref(), Some("code"));
        assert_eq!(suggest_package(&pk(&["a", "b"]), "https://x.org/deb"), None);
        assert_eq!(order_packages(pk(&["z", "code", "a", "code"]), Some("code")), pk(&["code", "a", "z"]));
        let html = r#"<a href="microsoft.asc">microsoft.asc</a> <a href='/keys/microsoft-2025.asc'>x</a> <a href="https://autre.example/k.asc">x</a> <a href="notes.txt">x</a>"#;
        assert_eq!(key_links(html, "https://packages.microsoft.com/keys/"), pk(&["https://packages.microsoft.com/keys/microsoft.asc", "https://packages.microsoft.com/keys/microsoft-2025.asc"]));
        assert_eq!(key_listings("https://packages.microsoft.com/yumrepos/vscode")[0], "https://packages.microsoft.com/keys/");
    }

    #[test]
    fn github_companions() {
        let assets: Vec<serde_json::Value> = serde_json::from_str(r#"[
            {"name":"outil_1.2.0_amd64.deb","browser_download_url":"https://x/outil_1.2.0_amd64.deb"},
            {"name":"outil_1.2.0_amd64.deb.asc","browser_download_url":"https://x/outil_1.2.0_amd64.deb.asc"},
            {"name":"outil_1.2.0_checksums.txt","browser_download_url":"https://x/sums"},
            {"name":"outil_1.2.0_checksums.txt.sig","browser_download_url":"https://x/sums.sig"}]"#).unwrap();
        let c = companions_of(&assets, "outil_1.2.0_amd64.deb");
        assert_eq!(c.sig_url.as_deref(), Some("https://x/outil_1.2.0_amd64.deb.asc"));
        assert_eq!(c.sums_url.as_deref(), Some("https://x/sums"));
        assert_eq!(c.sums_sig_url.as_deref(), Some("https://x/sums.sig"));
        assert!(companions_of(&assets[..1], "outil_1.2.0_amd64.deb").is_empty());
        let h = "a".repeat(64);
        let b = "b".repeat(64);
        assert_eq!(sha256_in_sums(&format!("{b}  autre.deb\n{h} *outil.deb\n"), "outil.deb"), Some(h.clone()));
        assert_eq!(sha256_in_sums(&format!("SHA256 (outil.deb) = {h}\n"), "outil.deb"), Some(h.clone()));
        assert_eq!(sha256_in_sums(&format!("{h}\n"), "outil.deb"), Some(h.clone()));
        assert_eq!(sha256_in_sums(&format!("{b}  ./dist/outil.deb\n"), "outil.deb"), Some(b));
        assert_eq!(sha256_in_sums("pas d'empreinte", "outil.deb"), None);
    }
}
