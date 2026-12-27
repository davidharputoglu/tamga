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
    /// Les clés au format binaire, à la suite (fichier .gpg pour « Signed-By » d'APT).
    pub fn to_binary(&self) -> Result<Vec<u8>> {
        use pgp::ser::Serialize as _;
        let mut out = Vec::new();
        for k in &self.keys {
            out.extend(k.to_bytes()?);
        }
        Ok(out)
    }

    /// Chaque clé en texte (« -----BEGIN PGP PUBLIC KEY BLOCK----- »), une par fichier pour rpm --import.
    pub fn to_armored_each(&self) -> Result<Vec<String>> {
        self.keys.iter().map(|k| Ok(k.to_armored_string(pgp::composed::ArmorOptions::default())?)).collect()
    }

    /// Lit un trousseau : texte (« -----BEGIN PGP PUBLIC KEY BLOCK----- ») ou binaire (.gpg).
    pub fn parse(bytes: &[u8]) -> Result<Keyring> {
        let text_start = bytes.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(0);
        let keys: Vec<SignedPublicKey> = if bytes[text_start..].starts_with(b"-----BEGIN") {
            match SignedPublicKey::from_armor_many(BufReader::new(&bytes[text_start..])) {
                Ok((it, _)) => it.filter_map(|k| k.ok()).collect(),
                Err(_) => Vec::new(),
            }
        } else {
            // Fichier « keybox » de GnuPG (pubring.kbx…) : on en sort les clés OpenPGP. Puis on retire les
            // paquets « trust » des anciens trousseaux de GnuPG : glissés entre un nom et sa signature, ils
            // feraient perdre ce nom (et les sous-clés, donc des signatures valables seraient refusées).
            let raw = keybox_keys(bytes).unwrap_or_else(|| bytes.to_vec());
            let clean = without_trust(&raw);
            let keys: Vec<SignedPublicKey> = match SignedPublicKey::from_bytes_many(BufReader::new(&clean[..])) {
                Ok(it) => it.filter_map(|k| k.ok()).collect(),
                Err(_) => Vec::new(),
            };
            keys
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
        self.keys.iter().map(|k| KeyInfo { fingerprint: hex::encode_upper(k.fingerprint().as_bytes()), user: user_of(k) }).collect()
    }

    /// Nom de l'éditeur dont la clé a cette empreinte (vide si la clé n'a pas de nom).
    pub fn user(&self, fingerprint: &str) -> String {
        self.keys.iter().find(|k| hex::encode_upper(k.fingerprint().as_bytes()).eq_ignore_ascii_case(fingerprint)).map(user_of).unwrap_or_default()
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

    /// Comme verify_detached (signature binaire), pour des données trop grandes pour la mémoire : `open`
    /// les redonne depuis le début, une fois par clé essayée (seulement les clés dont l'identifiant est
    /// celui de la signature).
    pub fn verify_detached_stream(&self, sig: &[u8], open: &dyn Fn() -> std::io::Result<Box<dyn std::io::Read>>) -> Result<String> {
        // Signature texte (« -----BEGIN PGP SIGNATURE----- », fichier .asc ou .sig) ou binaire.
        let start = sig.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(0);
        let parsed = if sig[start..].starts_with(b"-----BEGIN") {
            DetachedSignature::from_armor_single(BufReader::new(&sig[start..])).map(|(s, _)| s)
        } else {
            DetachedSignature::from_bytes(BufReader::new(sig))
        };
        let Ok(s) = parsed else { bail!("err.signature_invalid") };
        let s = s.signature;
        let ids: Vec<pgp::types::KeyId> = s.issuer_key_id().into_iter().cloned().collect();
        let wanted = |id: pgp::types::KeyId| ids.is_empty() || ids.contains(&id);
        fn try_key(s: &pgp::packet::Signature, k: &impl pgp::types::VerifyingKey, open: &dyn Fn() -> std::io::Result<Box<dyn std::io::Read>>) -> bool {
            open().map(|r| s.verify(k, r).is_ok()).unwrap_or(false)
        }
        for k in &self.keys {
            let ok = (wanted(k.primary_key.legacy_key_id()) && try_key(&s, &k.primary_key, open))
                || k.public_subkeys.iter().any(|sk| wanted(sk.key.legacy_key_id()) && try_key(&s, &sk.key, open));
            if ok {
                return Ok(hex::encode_upper(k.fingerprint().as_bytes()));
            }
        }
        bail!("err.signature_bad")
    }
}

/// Qui a signé un texte signé « en clair » (InRelease) : empreintes (sinon identifiants de clé) en
/// hexadécimal, lues sans rien vérifier — pour aller chercher la clé.
pub fn issuers_cleartext(text: &str) -> Vec<String> {
    match CleartextSignedMessage::from_string(text) {
        Ok((msg, _)) => msg.signatures().iter().flat_map(issuers_of).collect(),
        Err(_) => Vec::new(),
    }
}

/// Qui a signé une signature séparée (Release.gpg, repomd.xml.asc), texte ou binaire.
pub fn issuers_detached(sig: &[u8]) -> Vec<String> {
    let start = sig.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(0);
    let parsed = if sig[start..].starts_with(b"-----BEGIN") {
        DetachedSignature::from_armor_single(BufReader::new(&sig[start..])).map(|(s, _)| s)
    } else {
        DetachedSignature::from_bytes(BufReader::new(sig))
    };
    parsed.map(|s| issuers_of(&s.signature)).unwrap_or_default()
}

fn issuers_of(s: &pgp::packet::Signature) -> Vec<String> {
    let fps: Vec<String> = s.issuer_fingerprint().iter().map(|f| hex::encode_upper(f.as_bytes())).collect();
    if !fps.is_empty() {
        return fps;
    }
    s.issuer_key_id().iter().map(|k| hex::encode_upper(k.as_ref())).collect()
}

/// Le nom de la clé : celui marqué « principal » par l'éditeur, sinon le premier.
fn user_of(k: &SignedPublicKey) -> String {
    let users = &k.details.users;
    let u = users.iter().find(|u| u.is_primary()).or_else(|| users.first());
    u.map(|u| String::from_utf8_lossy(u.id.id()).trim().to_string()).unwrap_or_default()
}

/// Découpe des paquets OpenPGP bruts : (étiquette, début, fin). None si ce n'en est pas.
fn split_packets(b: &[u8]) -> Option<Vec<(u8, usize, usize)>> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let ctb = b[i];
        if ctb & 0x80 == 0 {
            return None;
        }
        let (tag, head, len) = if ctb & 0x40 != 0 {
            // Format récent.
            let o1 = *b.get(i + 1)? as usize;
            match o1 {
                0..=191 => (ctb & 0x3f, 2, o1),
                192..=223 => (ctb & 0x3f, 3, ((o1 - 192) << 8) + *b.get(i + 2)? as usize + 192),
                255 => (ctb & 0x3f, 6, u32::from_be_bytes(b.get(i + 2..i + 6)?.try_into().ok()?) as usize),
                // Longueurs partielles : jamais dans une clé publique.
                _ => return None,
            }
        } else {
            // Ancien format.
            let tag = (ctb >> 2) & 0x0f;
            match ctb & 3 {
                0 => (tag, 2, *b.get(i + 1)? as usize),
                1 => (tag, 3, u16::from_be_bytes(b.get(i + 1..i + 3)?.try_into().ok()?) as usize),
                2 => (tag, 5, u32::from_be_bytes(b.get(i + 1..i + 5)?.try_into().ok()?) as usize),
                _ => (tag, 1, b.len() - i - 1),
            }
        };
        let end = i.checked_add(head)?.checked_add(len)?;
        if end > b.len() {
            return None;
        }
        out.push((tag, i, end));
        i = end;
    }
    Some(out)
}

/// Les mêmes paquets sans les paquets « trust » (étiquette 12) des trousseaux de GnuPG.
fn without_trust(b: &[u8]) -> std::borrow::Cow<'_, [u8]> {
    match split_packets(b) {
        Some(p) if p.iter().any(|(t, _, _)| *t == 12) => {
            let mut out = Vec::with_capacity(b.len());
            for (_, s, e) in p.iter().filter(|(t, _, _)| *t != 12) {
                out.extend_from_slice(&b[*s..*e]);
            }
            std::borrow::Cow::Owned(out)
        }
        _ => std::borrow::Cow::Borrowed(b),
    }
}

/// Clés OpenPGP d'un fichier « keybox » de GnuPG 2.1 et plus (pubring.kbx, ou un .gpg créé par
/// « gpg --keyring fichier --import ») : une suite de blocs, ceux de type 2 contiennent une clé.
/// None si ce n'est pas un keybox.
fn keybox_keys(b: &[u8]) -> Option<Vec<u8>> {
    if b.len() < 32 || &b[8..12] != b"KBXf" {
        return None;
    }
    let be = |x: &[u8]| u32::from_be_bytes([x[0], x[1], x[2], x[3]]) as usize;
    let mut out = Vec::new();
    let mut i = 0;
    while i + 16 <= b.len() {
        let len = be(&b[i..]);
        if len < 16 || len > b.len() - i {
            break;
        }
        let blob = &b[i..i + len];
        if blob[4] == 2 {
            let (off, n) = (be(&blob[8..]), be(&blob[12..]));
            if let Some(k) = off.checked_add(n).and_then(|end| blob.get(off..end)) {
                out.extend_from_slice(k);
            }
        }
        i += len;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_key() {
        assert!(Keyring::parse(b"pas une cle").is_err());
        assert!(Keyring::parse(b"-----BEGIN PGP PUBLIC KEY BLOCK-----\n\nAAAA\n-----END PGP PUBLIC KEY BLOCK-----\n").is_err());
    }

    const PRIMARY: &str = "E7AE2C385BD9B98A2C8815D428BB90949AD30EE9";
    const NAME: &str = "TAMGA Test (subkey) <test@tamga.invalid>";
    const DATA: &[u8] = include_bytes!("../testdata/cles/donnees.txt");
    const SIG: &[u8] = include_bytes!("../testdata/cles/donnees.txt.sig");

    /// Vérifie le nom et une signature faite par la SOUS-clé (comme le font beaucoup d'éditeurs).
    fn check(ring: &Keyring) {
        let info = ring.info();
        assert_eq!(info.len(), 1);
        assert_eq!(info[0].fingerprint, PRIMARY);
        assert_eq!(info[0].user, NAME);
        assert_eq!(ring.user(&PRIMARY.to_lowercase()), NAME);
        assert_eq!(ring.verify_detached(DATA, SIG).unwrap(), PRIMARY);
        assert!(ring.verify_detached(b"Origin: autre chose\n", SIG).is_err());
        // Gros fichier lu par morceaux : signature binaire ou texte (« .asc », « .sig » armé).
        let open = || Ok(Box::new(std::io::Cursor::new(DATA.to_vec())) as Box<dyn std::io::Read>);
        assert_eq!(ring.verify_detached_stream(SIG, &open).unwrap(), PRIMARY);
        let armored = DetachedSignature::from_bytes(BufReader::new(SIG)).unwrap().to_armored_string(Default::default()).unwrap();
        assert_eq!(ring.verify_detached_stream(armored.as_bytes(), &open).unwrap(), PRIMARY);
        let other = || Ok(Box::new(std::io::Cursor::new(b"autre".to_vec())) as Box<dyn std::io::Read>);
        assert!(ring.verify_detached_stream(armored.as_bytes(), &other).is_err());
    }

    #[test]
    fn armored_binary_keybox() {
        check(&Keyring::parse(include_bytes!("../testdata/cles/sous-cle.asc")).unwrap());
        check(&Keyring::parse(include_bytes!("../testdata/cles/sous-cle.gpg")).unwrap());
        // « gpg --keyring fichier.gpg --import » crée un keybox de GnuPG, même avec l'extension .gpg.
        check(&Keyring::parse(include_bytes!("../testdata/cles/sous-cle.kbx")).unwrap());
    }

    /// Ancien trousseau de GnuPG (comme /usr/share/keyrings/ubuntu-archive-keyring.gpg) : un paquet
    /// « trust » après chaque paquet. Sans les retirer, le nom et la sous-clé disparaissaient.
    #[test]
    fn legacy_keyring_with_trust_packets() {
        let b = include_bytes!("../testdata/cles/sous-cle.gpg");
        let mut with_trust = Vec::new();
        for (_, s, e) in split_packets(b).unwrap() {
            with_trust.extend_from_slice(&b[s..e]);
            with_trust.extend_from_slice(&[0xb0, 0x02, 0x00, 0x00]);
        }
        check(&Keyring::parse(&with_trust).unwrap());
    }

    #[test]
    fn packet_lengths() {
        // Format récent, longueur sur deux octets (192 à 8383).
        let mut b = vec![0xc0 | 13, 192, 8];
        b.extend(std::iter::repeat(b'a').take(200));
        assert_eq!(split_packets(&b).unwrap(), vec![(13, 0, 203)]);
        // Trop court : pas des paquets.
        assert!(split_packets(&[0xb4, 10, 1]).is_none());
        assert!(split_packets(b"texte").is_none());
        assert!(keybox_keys(b"pas un keybox, mais assez long pour le test").is_none());
    }

    /// Les trousseaux d'Ubuntu, s'ils sont sur cet ordinateur : tous les noms sont lus.
    #[test]
    fn ubuntu_keyring_names() {
        let Ok(k) = std::fs::read("/usr/share/keyrings/ubuntu-archive-keyring.gpg") else { return };
        let info = Keyring::parse(&k).unwrap().info();
        assert!(!info.is_empty() && info.iter().all(|i| i.user.contains("<ftpmaster@ubuntu.com>") || i.user.contains("<cdimage@ubuntu.com>")), "{info:?}");
    }

    /// Avec la vraie clé et le vrai InRelease d'Ubuntu, s'ils sont sur cet ordinateur.
    #[test]
    fn ubuntu_inrelease() {
        let (Ok(k), Ok(t)) = (std::fs::read("/usr/share/keyrings/ubuntu-archive-keyring.gpg"), std::fs::read_to_string("/var/lib/apt/lists/archive.ubuntu.com_ubuntu_dists_noble_InRelease")) else {
            return;
        };
        let ring = Keyring::parse(&k).unwrap();
        // Ce trousseau contient des paquets « trust » : les noms doivent quand même apparaître.
        assert!(ring.info().iter().all(|i| i.user.contains("ubuntu.com")), "{:?}", ring.info());
        let (text, fp) = ring.verify_cleartext(&t).unwrap();
        assert!(ring.user(&fp).starts_with("Ubuntu Archive"));
        assert!(text.contains("Origin: Ubuntu"));
        assert_eq!(fp.len(), 40);
        let bad = t.replacen("Origin: Ubuntu", "Origin: Ubuntx", 1);
        assert!(ring.verify_cleartext(&bad).is_err());
        // Qui a signé, lu sans clé : pour aller chercher la clé sur un serveur de clés.
        let who = issuers_cleartext(&t);
        assert!(!who.is_empty() && ring.info().iter().any(|i| who.contains(&i.fingerprint)), "{who:?}");
    }

    #[test]
    fn issuers_of_detached_signature() {
        let who = issuers_detached(SIG);
        assert!(!who.is_empty() && who.iter().all(|w| w.len() == 40 || w.len() == 16), "{who:?}");
        assert!(issuers_detached(b"rien").is_empty());
        assert!(issuers_cleartext("pas signé").is_empty());
    }
}
