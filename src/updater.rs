//! Update check: <Url>/latest.json + latest.json.sig (Ed25519). The setup file is checked with SHA-256.

use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Public halves of the release signing keys (the private keys are kept only by the maintainer, never online).
/// An update is accepted when its latest.json is signed with any of them.
pub const PUBKEYS: [[u8; 32]; 3] = [
    // key 1 (2026-12-11, first key)
    [
        0x6e, 0xe1, 0x98, 0xb6, 0x15, 0x8f, 0x56, 0x45, 0x2c, 0xf6, 0x5d, 0x8e, 0xf8, 0xd2, 0x0f, 0x09,
        0xeb, 0x82, 0x68, 0x41, 0x44, 0xd7, 0x96, 0xfd, 0x5d, 0x06, 0xf9, 0xe2, 0x70, 0x92, 0x5b, 0x77,
    ],
    // key 2 (2026-12-11, second key, since 0.1.2)
    [0xaa, 0xa1, 0xa7, 0x3c, 0x20, 0x4e, 0xe3, 0x8e, 0xd5, 0xc4, 0x40, 0x8d, 0x92, 0x31, 0xb8, 0x44, 0x8d, 0xa3, 0xb7, 0xd5, 0x94, 0xbd, 0x10, 0x77, 0xd9, 0x24, 0xa2, 0x13, 0x0d, 0x47, 0x45, 0x36],
    // key 3 (2026-12-15, VPS key, since 0.1.3)
    [0x0e, 0x44, 0xd0, 0x04, 0x30, 0x1a, 0x64, 0xc1, 0xa3, 0xcf, 0xb0, 0xea, 0x99, 0xb8, 0x3f, 0x86, 0xe4, 0x9b, 0xea, 0xdd, 0x09, 0xa2, 0xc5, 0xfc, 0x47, 0xc4, 0x82, 0x9e, 0x85, 0xaf, 0x56, 0x0f],
];

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Latest {
    pub version: String,
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub notes: BTreeMap<String, String>,
}

impl Latest {
    pub fn notes_for(&self, lang: &str) -> String {
        self.notes.get(lang).or_else(|| self.notes.get("en")).cloned().unwrap_or_default()
    }
}

/// Checks the signature of latest.json and reads it.
pub fn verify_with(key: &[u8; 32], json: &[u8], sig: &[u8]) -> Result<Latest, String> {
    let vk = VerifyingKey::from_bytes(key).map_err(|e| format!("key: {e}"))?;
    let sig: [u8; 64] = sig.try_into().map_err(|_| "signature has a wrong size".to_string())?;
    vk.verify(json, &Signature::from_bytes(&sig)).map_err(|_| "signature is not valid".to_string())?;
    let l: Latest = serde_json::from_slice(json).map_err(|e| format!("latest.json: {e}"))?;
    if !l.url.starts_with("https://") || l.sha256.len() != 64 && !cfg!(test) {
        return Err("latest.json has a bad link or hash".into());
    }
    Ok(l)
}

pub fn verify(json: &[u8], sig: &[u8]) -> Result<Latest, String> {
    let mut err = String::new();
    for k in &PUBKEYS {
        match verify_with(k, json, sig) {
            Ok(l) => return Ok(l),
            Err(e) => err = e,
        }
    }
    Err(err)
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    crate::util::version_tuple(candidate) > crate::util::version_tuple(current)
}

pub fn sha256_hex(data: &[u8]) -> String {
    Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

/// "<base>/latest.json" with the base taken from the settings (trailing slash removed).
pub fn file_url(base: &str, name: &str) -> String {
    format!("{}/{name}", base.trim().trim_end_matches('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_KEY: [u8; 32] = [
        0xe8, 0x0a, 0xf1, 0xd7, 0x31, 0x26, 0x75, 0xba, 0x2f, 0x6b, 0x2a, 0xc0, 0xdd, 0xe6, 0x7f, 0x8f,
        0x82, 0x89, 0xb0, 0xe6, 0xef, 0xb9, 0xaa, 0x5e, 0x5e, 0x66, 0x0c, 0xba, 0xe9, 0x0a, 0x29, 0x8a,
    ];
    const JSON: &str = r#"{"version":"9.9.9","url":"https://example.org/Setup.exe","sha256":"abc","notes":{"en":"test"}}"#;
    const SIG: [u8; 64] = [
        0xbe, 0x11, 0x75, 0xe4, 0x53, 0x0d, 0xcd, 0x10, 0x44, 0x1e, 0x35, 0x0d, 0x2f, 0xfa, 0x5b, 0x3d,
        0x6c, 0x93, 0x06, 0x56, 0xba, 0x18, 0x94, 0x3e, 0x1c, 0xa2, 0x86, 0x83, 0x44, 0x31, 0x89, 0x97,
        0x59, 0x7b, 0x9f, 0x5c, 0x3d, 0x28, 0x73, 0x5c, 0xdb, 0xd4, 0x55, 0x5c, 0x55, 0x62, 0x7a, 0x3d,
        0xb2, 0xa4, 0x8c, 0x87, 0xa2, 0xee, 0x85, 0xd2, 0x98, 0xfe, 0x4a, 0xa0, 0x0d, 0xbf, 0xd5, 0x0c,
    ];

    /// Signed with the real second key: its public half in PUBKEYS is right.
    #[test]
    fn second_key_is_accepted() {
        const J: &str = r#"{"version":"9.9.8","url":"https://example.org/Home.exe","sha256":"abc","notes":{"en":"home key"}}"#;
        const S: [u8; 64] = [0x64, 0xb0, 0x4c, 0xc4, 0xf5, 0xe2, 0x09, 0x94, 0x6e, 0x95, 0x02, 0x21, 0xaa, 0xeb, 0xda, 0x4f, 0xd7, 0x11, 0x4a, 0xf5, 0xb4, 0x06, 0xc1, 0x75, 0xfa, 0xf1, 0x41, 0xb9, 0x5a, 0x14, 0x40, 0xf3, 0x6a, 0xc0, 0x6b, 0xb9, 0x44, 0x57, 0x26, 0xd0, 0x25, 0xf6, 0xd8, 0x79, 0x98, 0x19, 0xfb, 0xea, 0x54, 0x05, 0x0b, 0x28, 0xff, 0x9f, 0xde, 0x1a, 0xc1, 0x96, 0x16, 0x80, 0xdd, 0xaa, 0x33, 0x0b];
        assert_eq!(verify(J.as_bytes(), &S).unwrap().version, "9.9.8");
        assert!(verify(J.replace("9.9.8", "9.9.9").as_bytes(), &S).is_err());
    }

    /// Signed with the real third key (VPS): its public half in PUBKEYS is right.
    #[test]
    fn third_key_is_accepted() {
        const J: &str = r#"{"version":"9.9.7","url":"https://example.org/Vps.exe","sha256":"abc","notes":{"en":"vps key"}}"#;
        const S: [u8; 64] = [0x3e, 0x58, 0x45, 0x4e, 0xa2, 0x95, 0xdf, 0x4f, 0x34, 0x19, 0x50, 0xc0, 0xda, 0xa3, 0xfb, 0x7d, 0xe0, 0x84, 0xe6, 0xbd, 0x60, 0x9d, 0x0a, 0xd6, 0x27, 0xc6, 0xad, 0xb0, 0xf3, 0x73, 0x09, 0x4b, 0xf3, 0xb7, 0x60, 0xc5, 0x37, 0xb7, 0x9c, 0xf7, 0x46, 0x3d, 0x55, 0xf8, 0xae, 0x54, 0x46, 0x69, 0x1b, 0x8f, 0xee, 0x2e, 0x7f, 0x27, 0x1a, 0xfd, 0xc8, 0x88, 0xe5, 0x7f, 0xa0, 0x68, 0xbc, 0x01];
        assert_eq!(verify(J.as_bytes(), &S).unwrap().version, "9.9.7");
        assert!(verify(J.replace("9.9.7", "9.9.6").as_bytes(), &S).is_err());
    }

    #[test]
    fn good_signature() {
        let l = verify_with(&TEST_KEY, JSON.as_bytes(), &SIG).unwrap();
        assert_eq!(l.version, "9.9.9");
        assert_eq!(l.notes_for("lv"), "test");
    }

    #[test]
    fn bad_signature_or_changed_file() {
        let changed = JSON.replace("9.9.9", "9.9.8");
        assert!(verify_with(&TEST_KEY, changed.as_bytes(), &SIG).is_err());
        assert!(verify(JSON.as_bytes(), &SIG).is_err());
        assert!(verify_with(&TEST_KEY, JSON.as_bytes(), &SIG[..10]).is_err());
    }

    #[test]
    fn versions_and_hash() {
        assert!(is_newer("0.1.1", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(is_newer("1.0.0", "0.9.9"));
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(file_url("https://x/y/ ", "latest.json"), "https://x/y/latest.json");
    }
}
