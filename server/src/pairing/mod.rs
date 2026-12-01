mod routes;

use std::{
    collections::HashSet,
    path::PathBuf,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anyhow::Context;
use sha2::{Digest, Sha256};

pub use routes::{require_paired, routes, session_token};

const CODE_DIGITS: u32 = 6;
const CODE_LIFETIME: Duration = Duration::from_secs(120);
const MAX_CODE_FAILURES: u32 = 5;
const SESSION_TOKEN_BYTES: usize = 32;
const DEVICES_FILE: &str = "paired-devices.json";

pub struct PairingCode {
    pub digits: String,
    pub lifetime: Duration,
}

struct PendingCode {
    digits: String,
    expires_at: Instant,
    failures: u32,
}

#[derive(Default)]
struct State {
    device_hashes: HashSet<String>,
    pending: Option<PendingCode>,
}

/// Phones prove themselves with a session token issued once for a code that is only visible on the PC.
/// Only hashes of tokens are stored, so the file cannot be used to impersonate a phone.
pub struct Pairing {
    file: PathBuf,
    state: Mutex<State>,
}

impl Pairing {
    pub fn load_default() -> Self {
        Self::load(crate::app_data::dir().join(DEVICES_FILE))
    }

    pub fn load(file: PathBuf) -> Self {
        let device_hashes = std::fs::read(&file)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<HashSet<String>>(&bytes).ok())
            .unwrap_or_default();
        Self { file, state: Mutex::new(State { device_hashes, pending: None }) }
    }

    /// Replaces any code that is still pending.
    pub fn start_pairing(&self) -> anyhow::Result<PairingCode> {
        let digits = random_digits()?;
        self.state().pending =
            Some(PendingCode { digits: digits.clone(), expires_at: Instant::now() + CODE_LIFETIME, failures: 0 });
        Ok(PairingCode { digits, lifetime: CODE_LIFETIME })
    }

    /// Returns the new session token when `code` matches the pending code. A code works once and is
    /// dropped after too many wrong guesses.
    pub fn redeem(&self, code: &str) -> Option<String> {
        let entered: String = code.chars().filter(|c| !c.is_whitespace()).collect();
        let mut state = self.state();
        let pending = state.pending.as_mut()?;
        if Instant::now() >= pending.expires_at {
            state.pending = None;
            return None;
        }
        if !constant_time_eq(entered.as_bytes(), pending.digits.as_bytes()) {
            pending.failures += 1;
            if pending.failures >= MAX_CODE_FAILURES {
                state.pending = None;
            }
            return None;
        }
        state.pending = None;
        let token = match random_hex(SESSION_TOKEN_BYTES) {
            Ok(token) => token,
            Err(err) => {
                tracing::error!("pairing failed: {err:#}");
                return None;
            }
        };
        state.device_hashes.insert(hash(&token));
        self.persist(&state);
        Some(token)
    }

    pub fn is_authorized(&self, token: &str) -> bool {
        self.state().device_hashes.contains(&hash(token))
    }

    pub fn forget_all_phones(&self) {
        let mut state = self.state();
        state.device_hashes.clear();
        state.pending = None;
        self.persist(&state);
    }

    pub fn paired_phone_count(&self) -> usize {
        self.state().device_hashes.len()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn persist(&self, state: &State) {
        let result = (|| {
            if let Some(parent) = self.file.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&self.file, serde_json::to_vec(&state.device_hashes)?).context("writing paired phones")
        })();
        if let Err(err) = result {
            tracing::warn!("could not save paired phones, they will need to pair again after a restart: {err:#}");
        }
    }
}

fn hash(token: &str) -> String {
    to_hex(&Sha256::digest(token.as_bytes()))
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn random_hex(len: usize) -> anyhow::Result<String> {
    let mut bytes = vec![0u8; len];
    getrandom::fill(&mut bytes).map_err(|err| anyhow::anyhow!("no random numbers available: {err}"))?;
    Ok(to_hex(&bytes))
}

fn random_digits() -> anyhow::Result<String> {
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).map_err(|err| anyhow::anyhow!("no random numbers available: {err}"))?;
    let value = u64::from_le_bytes(bytes) % 10u64.pow(CODE_DIGITS);
    Ok(format!("{value:0width$}", width = CODE_DIGITS as usize))
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairing() -> Pairing {
        Pairing::load(std::env::temp_dir().join(format!("pocketdeck-pairing-{}.json", random_hex(6).unwrap())))
    }

    #[test]
    fn a_code_pairs_once() {
        let pairing = pairing();
        let code = pairing.start_pairing().unwrap();
        let token = pairing.redeem(&code.digits).expect("correct code is accepted");
        assert!(pairing.is_authorized(&token));
        assert!(pairing.redeem(&code.digits).is_none(), "codes are single use");
    }

    #[test]
    fn spaces_in_the_entered_code_are_ignored() {
        let pairing = pairing();
        let code = pairing.start_pairing().unwrap();
        let spaced = format!("{} {}", &code.digits[..3], &code.digits[3..]);
        assert!(pairing.redeem(&spaced).is_some());
    }

    #[test]
    fn no_code_means_nobody_can_pair() {
        assert!(pairing().redeem("000000").is_none());
    }

    #[test]
    fn too_many_wrong_guesses_burn_the_code() {
        let pairing = pairing();
        let code = pairing.start_pairing().unwrap();
        let wrong = if code.digits == "000000" { "111111" } else { "000000" };
        for _ in 0..MAX_CODE_FAILURES {
            assert!(pairing.redeem(wrong).is_none());
        }
        assert!(pairing.redeem(&code.digits).is_none());
    }

    #[test]
    fn unknown_tokens_are_refused() {
        assert!(!pairing().is_authorized("not-a-token"));
        assert!(!pairing().is_authorized(""));
    }

    #[test]
    fn pairing_survives_a_restart_and_can_be_revoked() {
        let first = pairing();
        let code = first.start_pairing().unwrap();
        let token = first.redeem(&code.digits).unwrap();
        let second = Pairing::load(first.file.clone());
        assert!(second.is_authorized(&token));
        assert_eq!(second.paired_phone_count(), 1);
        second.forget_all_phones();
        assert!(!second.is_authorized(&token));
        assert!(!Pairing::load(first.file.clone()).is_authorized(&token));
        let _ = std::fs::remove_file(&first.file);
    }

    #[test]
    fn the_stored_file_holds_no_usable_token() {
        let pairing = pairing();
        let code = pairing.start_pairing().unwrap();
        let token = pairing.redeem(&code.digits).unwrap();
        let stored = std::fs::read_to_string(&pairing.file).unwrap();
        assert!(!stored.contains(&token));
        let _ = std::fs::remove_file(&pairing.file);
    }
}
