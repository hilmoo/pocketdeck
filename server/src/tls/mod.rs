use std::path::Path;

use anyhow::Context;
use axum_server::tls_rustls::RustlsConfig;
use rustls_pki_types::{pem::PemObject, CertificateDer};
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair};
use sha2::{Digest, Sha256};

const CERT_FILE: &str = "tls-cert.pem";
const KEY_FILE: &str = "tls-key.pem";
const VALID_UNTIL_YEAR: i32 = 2100;
const SHORT_FINGERPRINT_BYTES: usize = 8;

/// The server's self-signed certificate. Phones trust it by fingerprint instead of by a certificate authority.
pub struct Identity {
    cert_pem: String,
    key_pem: String,
    fingerprint: [u8; 32],
}

impl Identity {
    pub fn load_or_create() -> anyhow::Result<Self> {
        Self::load_or_create_in(&crate::app_data::dir())
    }

    fn load_or_create_in(dir: &Path) -> anyhow::Result<Self> {
        let (cert_file, key_file) = (dir.join(CERT_FILE), dir.join(KEY_FILE));
        if let (Ok(cert_pem), Ok(key_pem)) = (std::fs::read_to_string(&cert_file), std::fs::read_to_string(&key_file)) {
            if let Ok(identity) = Self::from_pem(cert_pem, key_pem) {
                return Ok(identity);
            }
            tracing::warn!("the stored TLS certificate is unreadable, creating a new one; phones must trust it again");
        }
        let identity = Self::generate()?;
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        write_private(&key_file, &identity.key_pem)?;
        write_private(&cert_file, &identity.cert_pem)?;
        Ok(identity)
    }

    fn generate() -> anyhow::Result<Self> {
        let mut params = CertificateParams::new(vec!["pocketdeck.local".to_owned(), "localhost".to_owned()])
            .context("describing the TLS certificate")?;
        params.distinguished_name = DistinguishedName::new();
        params.distinguished_name.push(DnType::CommonName, "PocketDeck");
        params.not_before = rcgen::date_time_ymd(2024, 1, 1);
        params.not_after = rcgen::date_time_ymd(VALID_UNTIL_YEAR, 1, 1);
        let key = KeyPair::generate().context("generating the TLS key")?;
        let cert = params.self_signed(&key).context("signing the TLS certificate")?;
        Self::from_pem(cert.pem(), key.serialize_pem())
    }

    fn from_pem(cert_pem: String, key_pem: String) -> anyhow::Result<Self> {
        let der = CertificateDer::from_pem_slice(cert_pem.as_bytes()).context("the TLS certificate is not valid PEM")?;
        let fingerprint: [u8; 32] = Sha256::digest(&der).into();
        Ok(Self { cert_pem, key_pem, fingerprint })
    }

    pub async fn rustls_config(&self) -> anyhow::Result<RustlsConfig> {
        RustlsConfig::from_pem(self.cert_pem.clone().into_bytes(), self.key_pem.clone().into_bytes())
            .await
            .context("loading the TLS certificate")
    }

    /// Shown on the PC and on the phone so the person pairing can compare them.
    pub fn short_fingerprint(&self) -> String {
        self.fingerprint[..SHORT_FINGERPRINT_BYTES]
            .chunks(2)
            .map(|pair| pair.iter().map(|byte| format!("{byte:02X}")).collect::<String>())
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[cfg(test)]
    fn full_fingerprint_hex(&self) -> String {
        self.fingerprint.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

pub fn install_crypto_provider() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

fn write_private(path: &Path, contents: &str) -> anyhow::Result<()> {
    std::fs::write(path, contents).with_context(|| format!("writing {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("pocketdeck-tls-{}", crate::pairing::random_hex(6).unwrap()))
    }

    #[test]
    fn the_certificate_is_created_once_and_reused() {
        let dir = temp_dir();
        let first = Identity::load_or_create_in(&dir).unwrap();
        let second = Identity::load_or_create_in(&dir).unwrap();
        assert_eq!(first.full_fingerprint_hex(), second.full_fingerprint_hex());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_corrupt_certificate_is_replaced() {
        let dir = temp_dir();
        let first = Identity::load_or_create_in(&dir).unwrap();
        std::fs::write(dir.join(CERT_FILE), "garbage").unwrap();
        let second = Identity::load_or_create_in(&dir).unwrap();
        assert_ne!(first.full_fingerprint_hex(), second.full_fingerprint_hex());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_short_fingerprint_is_four_groups_of_hex() {
        let identity = Identity::load_or_create_in(&temp_dir()).unwrap();
        let short = identity.short_fingerprint();
        assert_eq!(short.split(' ').count(), 4);
        assert!(short.split(' ').all(|group| group.len() == 4 && group.chars().all(|c| c.is_ascii_hexdigit())));
    }
}
