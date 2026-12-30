//! The public keys with which Mojang signs the chat keys of players
//! ([ADR-2622](../../../../docs/adr/ADR-2622-signed-chat-is-relayed.md)).

use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;

use super::{SessionError, SessionService, failed, unavailable};

pub(super) const PUBLIC_KEYS: &str = "/discovery/authentication/endpoints/getPublicKeys/uri";

/// The most keys orewyn takes: each one costs a signature check for every
/// chat session.
const MAX_KEYS: usize = 16;

/// How long good keys are used before they are read again.
const DAY: Duration = Duration::from_hours(24);

/// The first wait after a failure, while there are no keys yet.
const RETRY: Duration = Duration::from_mins(5);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    player_certificate_keys: Vec<Key>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Key {
    public_key: String,
}

/// The keys in the answer of the service, in DER.
pub(super) fn certificate_keys(text: &str) -> Result<Vec<Vec<u8>>, SessionError> {
    let answer: Answer = serde_json::from_str(text).map_err(unavailable)?;
    let keys = answer.player_certificate_keys;
    if keys.is_empty() || keys.len() > MAX_KEYS {
        let count = keys.len();
        return Err(unavailable(format!(
            "the answer has {count} keys, not 1 to {MAX_KEYS}"
        )));
    }
    keys.iter()
        .map(|key| STANDARD.decode(&key.public_key).map_err(unavailable))
        .collect()
}

impl SessionService {
    /// Mojang's keys for the chat keys of players, as X.509 in DER.
    ///
    /// # Errors
    ///
    /// Fails if the service cannot answer.
    pub async fn public_keys(&self) -> Result<Vec<Vec<u8>>, SessionError> {
        let url = self.endpoint(PUBLIC_KEYS).await?;
        let response = self.send(self.http.get(&url)).await.map_err(failed)?;
        let body = self.found(response).await?;
        certificate_keys(&body.ok_or_else(|| unavailable("there are no public keys"))?)
    }
}

/// The wait before the next read of the keys.
#[derive(Debug, Default)]
struct Schedule {
    succeeded: bool,
    failures: u32,
}

impl Schedule {
    fn next(&mut self, ok: bool) -> Duration {
        self.succeeded |= ok;
        if self.succeeded {
            return DAY;
        }
        let wait = RETRY * (1 << self.failures.min(6));
        self.failures = self.failures.saturating_add(1);
        wait
    }
}

/// The current keys of Mojang, shared by every clone. Empty until the first
/// read succeeds.
#[derive(Debug, Clone, Default)]
pub struct ServiceKeys(Arc<RwLock<Arc<[Vec<u8>]>>>);

impl ServiceKeys {
    /// The keys of the last read that succeeded.
    #[must_use]
    pub fn current(&self) -> Arc<[Vec<u8>]> {
        Arc::clone(&self.0.read().unwrap_or_else(PoisonError::into_inner))
    }

    /// Reads the keys from `service` now and then every day. It retries
    /// sooner while it has none, and keeps the old ones when a later read
    /// fails. It never returns: the caller ends the task.
    #[expect(clippy::infinite_loop, reason = "it runs as a task of its own")]
    pub async fn refresh(&self, service: &SessionService) {
        let mut schedule = Schedule::default();
        loop {
            let read = service.public_keys().await;
            let ok = read.is_ok();
            if let Ok(keys) = read {
                *self.0.write().unwrap_or_else(PoisonError::into_inner) = keys.into();
            }
            orewyn_model::clock::sleep(schedule.next(ok)).await;
        }
    }
}

#[cfg(test)]
mod tests;
