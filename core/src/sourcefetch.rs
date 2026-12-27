//! Code source donné par un lien : TAMGA le télécharge et le dépaquette dans un dossier, prêt à être
//! fabriqué. Projet GitHub (sa dernière version publiée, sinon la branche principale), GitLab, Codeberg
//! (et autres Forgejo/Gitea), archive (.tar.gz, .tar.xz, .tar.bz2, .tar.zst, .tgz, .zip) ou dépôt git
//! (« … .git », cloné avec git).
//!
//! Source code given by a link: TAMGA downloads it and unpacks it into a folder, ready to be built.

use crate::follow::Net;
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Ce que désigne un lien.
#[derive(Clone, Debug, PartialEq)]
pub enum Link {
    /// Projet GitHub (« propriétaire/projet »), et la version demandée (tag ou branche) s'il y en a une.
    GitHub { repo: String, rev: Option<String> },
    /// Projet GitLab : site et chemin (« gitlab.com », « groupe/projet »).
    GitLab { host: String, path: String },
    /// Projet Forgejo / Gitea (Codeberg…) : site et « propriétaire/projet ».
    Gitea { host: String, repo: String },
    /// Archive à télécharger.
    Archive { url: String },
    /// Dépôt git à cloner.
    Git { url: String },
}

/// Code source téléchargé.
#[derive(Clone, Debug, Serialize)]
pub struct Fetched {
    /// Dossier du code source.
    pub dir: PathBuf,
    /// Nom du projet (« nsxiv »).
    pub name: String,
    /// Version publiée (« 34 », sans le « v »), si le lien en donne une.
    pub version: Option<String>,
    /// Ce qui a été téléchargé (adresse de l'archive, ou du dépôt git).
    pub from: String,
}

const ARCHIVES: &[&str] = &[".tar.gz", ".tgz", ".tar.xz", ".txz", ".tar.bz2", ".tbz2", ".tar.zst", ".tar", ".zip"];

/// Le lien est-il une adresse (et pas un dossier ou un fichier de cet ordinateur) ?
pub fn is_link(s: &str) -> bool {
    let s = s.trim();
    s.starts_with("https://") || s.starts_with("http://") || s.starts_with("git@") || s.starts_with("github.com/") || s.starts_with("gitlab.com/") || s.starts_with("codeberg.org/")
}

/// Comprend un lien.
pub fn classify(input: &str) -> Result<Link> {
    let s = input.trim();
    if s.starts_with("http://") {
        bail!("err.follow_not_https");
    }
    if s.starts_with("git@") {
        return Ok(Link::Git { url: s.to_string() });
    }
    let s = if s.starts_with("https://") { s.to_string() } else { format!("https://{s}") };
    let path_only = s.split(['?', '#']).next().unwrap_or(&s).trim_end_matches('/');
    let low = path_only.to_ascii_lowercase();
    if ARCHIVES.iter().any(|e| low.ends_with(e)) {
        return Ok(Link::Archive { url: s.clone() });
    }
    if low.ends_with(".git") {
        // Projet GitHub donné par son adresse « .git » : son archive, pas besoin de git.
        if let Some(r) = low.strip_prefix("https://github.com/") {
            let parts: Vec<&str> = r.trim_end_matches(".git").split('/').collect();
            if parts.len() == 2 {
                let orig = &path_only["https://github.com/".len()..path_only.len() - 4];
                return Ok(Link::GitHub { repo: orig.to_string(), rev: None });
            }
        }
        return Ok(Link::Git { url: path_only.to_string() });
    }
    let after = &path_only["https://".len()..];
    let (host, rest) = after.split_once('/').unwrap_or((after, ""));
    let host = host.trim_start_matches("www.").to_ascii_lowercase();
    let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
    if host == "github.com" && parts.len() >= 2 {
        let repo = format!("{}/{}", parts[0], parts[1]);
        // « …/releases/tag/v1.2 », « …/tree/develop » : cette version-là.
        let rev = match parts.get(2..) {
            Some(["releases", "tag", t, ..]) | Some(["tree", t, ..]) => Some(crate::follow::percent_decode(t)),
            _ => None,
        };
        return Ok(Link::GitHub { repo, rev });
    }
    if (host == "gitlab.com" || host.starts_with("gitlab.")) && parts.len() >= 2 {
        let end = parts.iter().position(|p| *p == "-").unwrap_or(parts.len());
        return Ok(Link::GitLab { host, path: parts[..end].join("/") });
    }
    if (host == "codeberg.org" || host.starts_with("gitea.") || host.starts_with("forgejo.")) && parts.len() >= 2 {
        return Ok(Link::Gitea { host, repo: format!("{}/{}", parts[0], parts[1]) });
    }
    bail!("err.source_link_unknown")
}

/// « v1.2.3 » → « 1.2.3 » ; « release-2.0 » → « 2.0 ».
pub fn version_of_tag(tag: &str) -> String {
    let t = tag.trim();
    let start = t.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
    t[start..].to_string()
}

/// Dossier où les codes sources téléchargés sont dépaquetés (~/.cache/tamga/sources).
pub fn cache_dir() -> PathBuf {
    dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("tamga").join("sources")
}

/// Nom de dossier sans danger.
fn safe(s: &str) -> String {
    let v: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || "._-+".contains(c) { c } else { '-' }).collect();
    let v = v.trim_matches(['-', '.']).to_string();
    if v.is_empty() {
        "source".into()
    } else {
        v
    }
}

/// Télécharge le code source et le dépaquette. `say(étape, détail)` : avancement.
pub fn fetch(input: &str, net: &Net, say: &dyn Fn(&str, &str)) -> Result<Fetched> {
    fetch_at(input, None, net, say)
}

/// Dernière version publiée d'un projet : (tag, adresse de son archive, nom du projet). Sans version
/// publiée, le tag le plus récent ; sans tag, erreur (rien à suivre).
pub fn latest(input: &str, net: &Net) -> Result<(String, String, String)> {
    let link = classify(input)?;
    let json = |u: &str| net.try_get(u).ok().flatten().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let newest_tag = |v: Option<serde_json::Value>| -> Option<String> {
        v?.as_array()?.iter().filter_map(|t| t["name"].as_str().map(str::to_string)).max_by(|a, b| crate::follow::version_cmp(&version_of_tag(a), &version_of_tag(b)))
    };
    match &link {
        Link::GitHub { repo, .. } => {
            let tag = crate::follow::github_release(net, repo).ok().and_then(|j| j["tag_name"].as_str().map(str::to_string)).or_else(|| newest_tag(json(&format!("https://api.github.com/repos/{repo}/tags")))).context("err.follow_no_release")?;
            let name = repo.rsplit('/').next().unwrap_or(repo).to_string();
            Ok((tag.clone(), format!("https://github.com/{repo}/archive/{}.tar.gz", url_part(&tag)), name))
        }
        Link::GitLab { host, path } => {
            let enc = path.replace('/', "%2F");
            let tag = json(&format!("https://{host}/api/v4/projects/{enc}/releases/permalink/latest")).and_then(|j| j["tag_name"].as_str().map(str::to_string)).or_else(|| newest_tag(json(&format!("https://{host}/api/v4/projects/{enc}/repository/tags")))).context("err.follow_no_release")?;
            let name = path.rsplit('/').next().unwrap_or(path).to_string();
            Ok((tag.clone(), format!("https://{host}/api/v4/projects/{enc}/repository/archive.tar.gz?sha={}", url_part(&tag)), name))
        }
        Link::Gitea { host, repo } => {
            let tag = json(&format!("https://{host}/api/v1/repos/{repo}/releases/latest")).and_then(|j| j["tag_name"].as_str().map(str::to_string)).or_else(|| newest_tag(json(&format!("https://{host}/api/v1/repos/{repo}/tags")))).context("err.follow_no_release")?;
            let name = repo.rsplit('/').next().unwrap_or(repo).to_string();
            Ok((tag.clone(), format!("https://{host}/{repo}/archive/{}.tar.gz", url_part(&tag)), name))
        }
        _ => bail!("err.source_follow_link"),
    }
}

/// Comme `fetch`, à une version donnée (tag) pour un projet GitHub, GitLab ou Codeberg.
pub fn fetch_at(input: &str, rev: Option<&str>, net: &Net, say: &dyn Fn(&str, &str)) -> Result<Fetched> {
    let mut link = classify(input)?;
    if let (Some(r), Link::GitHub { rev: lr, .. }) = (rev, &mut link) {
        *lr = Some(r.to_string());
    }
    let forced = rev.map(str::to_string);
    crate::vlog!("source", "lien : {link:?}");
    let (url, name, version, git) = match &link {
        Link::GitHub { repo, rev } => {
            let name = repo.rsplit('/').next().unwrap_or(repo).to_string();
            let tag = match rev {
                Some(r) => Some(r.clone()),
                // Dernière version publiée ; sans version publiée, la branche principale.
                None => crate::follow::github_release(net, repo).ok().and_then(|j| j["tag_name"].as_str().map(str::to_string)),
            };
            let url = match &tag {
                Some(t) => format!("https://github.com/{repo}/archive/{}.tar.gz", url_part(t)),
                None => format!("https://github.com/{repo}/archive/HEAD.tar.gz"),
            };
            (url, name, tag.as_deref().map(version_of_tag).filter(|v| !v.is_empty()), false)
        }
        Link::GitLab { host, path } => {
            let enc = path.replace('/', "%2F");
            let name = path.rsplit('/').next().unwrap_or(path).to_string();
            let tag = forced.clone().or_else(|| {
                net.try_get(&format!("https://{host}/api/v4/projects/{enc}/releases/permalink/latest"))
                    .ok()
                    .flatten()
                    .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                    .and_then(|j| j["tag_name"].as_str().map(str::to_string))
            });
            let url = match &tag {
                Some(t) => format!("https://{host}/api/v4/projects/{enc}/repository/archive.tar.gz?sha={}", url_part(t)),
                None => format!("https://{host}/api/v4/projects/{enc}/repository/archive.tar.gz"),
            };
            (url, name, tag.as_deref().map(version_of_tag).filter(|v| !v.is_empty()), false)
        }
        Link::Gitea { host, repo } => {
            let name = repo.rsplit('/').next().unwrap_or(repo).to_string();
            let api = |p: &str| net.try_get(&format!("https://{host}/api/v1/repos/{repo}{p}")).ok().flatten().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
            let tag = forced.clone().or_else(|| api("/releases/latest").and_then(|j| j["tag_name"].as_str().map(str::to_string)));
            let rev = match &tag {
                Some(t) => t.clone(),
                None => api("").and_then(|j| j["default_branch"].as_str().map(str::to_string)).unwrap_or_else(|| "main".into()),
            };
            (format!("https://{host}/{repo}/archive/{}.tar.gz", url_part(&rev)), name, tag.as_deref().map(version_of_tag).filter(|v| !v.is_empty()), false)
        }
        Link::Archive { url } => {
            let file = url.split(['?', '#']).next().unwrap_or(url).rsplit('/').next().unwrap_or("source").to_string();
            let stem = ARCHIVES.iter().find_map(|e| file.to_ascii_lowercase().strip_suffix(e).map(|s| file[..s.len()].to_string())).unwrap_or(file);
            // « nsxiv-34 » → nsxiv, 34
            let (name, version) = match stem.char_indices().find(|(i, c)| (*c == '-' || *c == '_') && stem[i + 1..].starts_with(|d: char| d.is_ascii_digit() || d == 'v')) {
                Some((i, _)) => (stem[..i].to_string(), Some(version_of_tag(&stem[i + 1..])).filter(|v| !v.is_empty())),
                None => (stem.clone(), None),
            };
            (url.clone(), name, version, false)
        }
        Link::Git { url } => {
            let name = url.trim_end_matches('/').trim_end_matches(".git").rsplit(['/', ':']).next().unwrap_or("source").to_string();
            (url.clone(), name, None, true)
        }
    };
    let base = cache_dir();
    std::fs::create_dir_all(&base)?;
    let dest = base.join(safe(&format!("{name}-{}", version.clone().unwrap_or_else(|| "dernier".into()))));
    if dest.exists() {
        // Dossier de TAMGA (cache) : recommencé à neuf.
        std::fs::remove_dir_all(&dest).with_context(|| dest.display().to_string())?;
    }
    if git {
        if crate::distro::which("git").is_none() {
            bail!("err.source_need_git");
        }
        say("source.clone", &url);
        let out = std::process::Command::new("git").args(["clone", "--depth", "1", "--recurse-submodules", "--shallow-submodules", &url]).arg(&dest).output()?;
        if !out.status.success() {
            bail!("err.source_download: {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or(""));
        }
        return Ok(Fetched { dir: dest, name, version, from: url });
    }
    say("source.download", &url);
    let tmp = tempfile::Builder::new().prefix("tamga-source-").tempdir()?;
    let file = tmp.path().join("archive");
    net.download(&url, &file, &|done, total| {
        let d = match total {
            Some(t) if t > 0 => format!("{} / {}", crate::journal::size(done), crate::journal::size(t)),
            _ => crate::journal::size(done),
        };
        say("source.progress", &d);
    })
    .map_err(|e| anyhow::anyhow!("err.source_download: {e}"))?;
    say("source.unpack", &dest.to_string_lossy());
    std::fs::create_dir_all(&dest)?;
    unpack(&file, &dest)?;
    let dir = single_top(&dest);
    Ok(Fetched { dir, name, version, from: url })
}

/// « v1.0/b » → « v1.0%2Fb » (morceau d'adresse).
fn url_part(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || "-._~".contains(c) { c.to_string() } else { format!("%{:02X}", c as u32) }).collect()
}

/// Dépaquette une archive tar (compressée ou non) ou zip dans `dest`. Les chemins qui sortiraient du
/// dossier (« ../ », chemins absolus) sont refusés.
pub fn unpack(archive: &Path, dest: &Path) -> Result<()> {
    let mut head = [0u8; 4];
    let n = std::fs::File::open(archive)?.read(&mut head)?;
    if n >= 4 && &head == b"PK\x03\x04" {
        let mut z = zip::ZipArchive::new(std::fs::File::open(archive)?).context("err.source_unpack")?;
        for i in 0..z.len() {
            let mut f = z.by_index(i)?;
            let Some(rel) = f.enclosed_name() else { bail!("err.source_unpack") };
            let out = dest.join(rel);
            if f.is_dir() {
                std::fs::create_dir_all(&out)?;
                continue;
            }
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p)?;
            }
            let mut w = std::fs::File::create(&out)?;
            std::io::copy(&mut f, &mut w)?;
            #[cfg(unix)]
            if let Some(m) = f.unix_mode() {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(m & 0o777));
            }
        }
        return Ok(());
    }
    let r = crate::compress::auto_decoder(std::io::BufReader::new(std::fs::File::open(archive)?))?;
    let mut t = tar::Archive::new(r);
    t.set_preserve_permissions(true);
    t.set_overwrite(true);
    for e in t.entries().context("err.source_unpack")? {
        let mut e = e.context("err.source_unpack")?;
        // Pas de fichiers spéciaux (périphériques…) ; unpack_in refuse ce qui sortirait du dossier.
        let kind = e.header().entry_type();
        if !(kind.is_file() || kind.is_dir() || kind.is_symlink() || kind.is_hard_link()) {
            continue;
        }
        if !e.unpack_in(dest).context("err.source_unpack")? {
            bail!("err.source_unpack");
        }
    }
    Ok(())
}

/// Archive avec un seul dossier à la racine (« nsxiv-34/ ») : ce dossier-là.
pub fn single_top(dest: &Path) -> PathBuf {
    let items: Vec<PathBuf> = std::fs::read_dir(dest).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| !p.file_name().is_some_and(|n| n.to_string_lossy() == "pax_global_header")).collect()).unwrap_or_default();
    if items.len() == 1 && items[0].is_dir() {
        items[0].clone()
    } else {
        dest.to_path_buf()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        assert_eq!(classify("https://github.com/nsxiv/nsxiv").unwrap(), Link::GitHub { repo: "nsxiv/nsxiv".into(), rev: None });
        assert_eq!(classify("github.com/sharkdp/hexyl/").unwrap(), Link::GitHub { repo: "sharkdp/hexyl".into(), rev: None });
        assert_eq!(classify("https://github.com/sharkdp/hexyl.git").unwrap(), Link::GitHub { repo: "sharkdp/hexyl".into(), rev: None });
        assert_eq!(classify("https://github.com/a/b/releases/tag/v1.2").unwrap(), Link::GitHub { repo: "a/b".into(), rev: Some("v1.2".into()) });
        assert_eq!(classify("https://github.com/a/b/tree/dev").unwrap(), Link::GitHub { repo: "a/b".into(), rev: Some("dev".into()) });
        assert_eq!(classify("https://gitlab.com/g/sous/projet/-/tree/main").unwrap(), Link::GitLab { host: "gitlab.com".into(), path: "g/sous/projet".into() });
        assert_eq!(classify("https://codeberg.org/nsxiv/nsxiv").unwrap(), Link::Gitea { host: "codeberg.org".into(), repo: "nsxiv/nsxiv".into() });
        assert_eq!(classify("https://example.org/dl/nsxiv-34.tar.gz?x=1").unwrap(), Link::Archive { url: "https://example.org/dl/nsxiv-34.tar.gz?x=1".into() });
        assert_eq!(classify("https://git.example.org/projet.git").unwrap(), Link::Git { url: "https://git.example.org/projet.git".into() });
        assert!(classify("http://example.org/a.tar.gz").is_err());
        assert!(classify("https://example.org/page").is_err());
        assert!(is_link("https://x") && is_link("github.com/a/b") && !is_link("/home/a/src"));
        assert_eq!(version_of_tag("v1.2.3"), "1.2.3");
        assert_eq!(version_of_tag("release-2.0"), "2.0");
        assert_eq!(url_part("v1.0/b"), "v1.0%2Fb");
    }

    #[test]
    fn unpack_tar_and_zip() {
        let d = tempfile::tempdir().unwrap();
        // tar.gz avec un seul dossier à la racine.
        let tgz = d.path().join("p.tar.gz");
        {
            let f = std::fs::File::create(&tgz).unwrap();
            let gz = flate2::write::GzEncoder::new(f, flate2::Compression::default());
            let mut b = tar::Builder::new(gz);
            let mut h = tar::Header::new_gnu();
            h.set_size(5);
            h.set_mode(0o755);
            h.set_cksum();
            b.append_data(&mut h, "projet-1.0/configure", &b"hello"[..]).unwrap();
            b.into_inner().unwrap().finish().unwrap();
        }
        let out = d.path().join("out");
        std::fs::create_dir_all(&out).unwrap();
        unpack(&tgz, &out).unwrap();
        let top = single_top(&out);
        assert_eq!(top, out.join("projet-1.0"));
        assert_eq!(std::fs::read(top.join("configure")).unwrap(), b"hello");
        // zip
        let zp = d.path().join("p.zip");
        {
            let mut z = zip::ZipWriter::new(std::fs::File::create(&zp).unwrap());
            z.start_file("a/b.txt", zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut z, b"zip").unwrap();
            z.finish().unwrap();
        }
        let out2 = d.path().join("out2");
        std::fs::create_dir_all(&out2).unwrap();
        unpack(&zp, &out2).unwrap();
        assert_eq!(std::fs::read(out2.join("a/b.txt")).unwrap(), b"zip");
    }
}
