//! Signatures OpenPGP des éditeurs : TAMGA importe la clé d'un éditeur et vérifie avec elle ce qu'il
//! télécharge de son dépôt — InRelease (APT), Release + Release.gpg, repomd.xml + repomd.xml.asc
//! (dnf, zypper), fichiers .sig ou .asc à côté d'un paquet. Une signature qui ne correspond à aucune
//! clé importée est refusée.
//!
//! OpenPGP signatures from software publishers: TAMGA imports a publisher's key and checks what it
//! downloads from their repository with it. A signature that matches no imported key is refused.

use anyhow::{bail, Result};
use pgp::composed::{CleartextSignedMessage, Deserializable, DetachedSignature, SignedPublicKey};
use pgp::types::KeyDetails;
use std::io::BufReader;

/// Clés publiques d'un éditeur (un fichier .asc ou .gpg peut en contenir plusieurs).
pub struct Keyring {
    keys: Vec<SignedPublicKey>,
}

/// Une clé, pour l'afficher : empreinte et nom de l'éditeur.
#[derive(Clone, Debug, serde::Serialize)]
pub struct KeyInfo {
    pub fingerprint: String,
    pub user: String,
}

impl Keyring {
    /// Lit un trousseau : texte (« -----BEGIN PGP PUBLIC KEY BLOCK----- ») ou binaire (.gpg).
    pub fn parse(bytes: &[u8]) -> Result<Keyring> {
        let text_start = bytes.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(0);
        let keys: Vec<SignedPublicKey> = if bytes[text_start..].starts_with(b"-----BEGIN") {
            match SignedPublicKey::from_armor_many(BufReader::new(&bytes[text_start..])) {
                Ok((it, _)) => it.filter_map(|k| k.ok()).collect(),
                Err(_) => Vec::new(),
            }
        } else {
            match SignedPublicKey::from_bytes_many(BufReader::new(bytes)) {
                Ok(it) => it.filter_map(|k| k.ok()).collect(),
                Err(_) => Vec::new(),
            }
        };
        if keys.is_empty() {
            bail!("err.key_invalid");
        }
        Ok(Keyring { keys })
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Empreintes et noms des clés (pour que l'utilisateur les compare à celles du site de l'éditeur).
    pub fn info(&self) -> Vec<KeyInfo> {
        self.keys
            .iter()
            .map(|k| KeyInfo {
                fingerprint: hex::encode_upper(k.fingerprint().as_bytes()),
                user: k.details.users.first().map(|u| String::from_utf8_lossy(u.id.id()).into_owned()).unwrap_or_default(),
            })
            .collect()
    }

    /// Essaie chaque clé (la principale puis ses sous-clés) ; retourne l'empreinte de celle qui signe.
    fn find(&self, ok_primary: impl Fn(&pgp::packet::PublicKey) -> bool, ok_sub: impl Fn(&pgp::packet::PublicSubkey) -> bool) -> Option<String> {
        for k in &self.keys {
            if ok_primary(&k.primary_key) || k.public_subkeys.iter().any(|s| ok_sub(&s.key)) {
                return Some(hex::encode_upper(k.fingerprint().as_bytes()));
            }
        }
        None
    }

    /// Vérifie un texte signé « en clair » (InRelease). Retourne le texte (fins de ligne \n) et
    /// l'empreinte de la clé qui l'a signé.
    pub fn verify_cleartext(&self, text: &str) -> Result<(String, String)> {
        let Ok((msg, _)) = CleartextSignedMessage::from_string(text) else { bail!("err.signature_invalid") };
        let Some(fp) = self.find(|k| msg.verify(k).is_ok(), |k| msg.verify(k).is_ok()) else { bail!("err.signature_bad") };
        Ok((msg.signed_text().replace("\r\n", "\n"), fp))
    }

    /// Vérifie une signature séparée (Release.gpg, repomd.xml.asc, paquet.sig…), texte ou binaire.
    /// Retourne l'empreinte de la clé qui a signé.
    pub fn verify_detached(&self, data: &[u8], sig: &[u8]) -> Result<String> {
        let start = sig.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(0);
        let parsed = if sig[start..].starts_with(b"-----BEGIN") {
            DetachedSignature::from_armor_single(BufReader::new(&sig[start..])).map(|(s, _)| s)
        } else {
            DetachedSignature::from_bytes(BufReader::new(sig))
        };
        let Ok(s) = parsed else { bail!("err.signature_invalid") };
        let Some(fp) = self.find(|k| s.verify(k, data).is_ok(), |k| s.verify(k, data).is_ok()) else { bail!("err.signature_bad") };
        Ok(fp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_key() {
        assert!(Keyring::parse(b"pas une cle").is_err());
        assert!(Keyring::parse(b"-----BEGIN PGP PUBLIC KEY BLOCK-----\n\nAAAA\n-----END PGP PUBLIC KEY BLOCK-----\n").is_err());
    }

    /// Avec la vraie clé et le vrai InRelease d'Ubuntu, s'ils sont sur cet ordinateur.
    #[test]
    fn ubuntu_inrelease() {
        let (Ok(k), Ok(t)) = (std::fs::read("/usr/share/keyrings/ubuntu-archive-keyring.gpg"), std::fs::read_to_string("/var/lib/apt/lists/archive.ubuntu.com_ubuntu_dists_noble_InRelease")) else {
            return;
        };
        let ring = Keyring::parse(&k).unwrap();
        let (text, fp) = ring.verify_cleartext(&t).unwrap();
        assert!(text.contains("Origin: Ubuntu"));
        assert_eq!(fp.len(), 40);
        let bad = t.replacen("Origin: Ubuntu", "Origin: Ubuntx", 1);
        assert!(ring.verify_cleartext(&bad).is_err());
    }
}
