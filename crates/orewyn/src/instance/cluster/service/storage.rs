//! The storage of a service instance. No plugin can provide it
//! ([ADR-0479](../../../../../../docs/adr/ADR-0479-only-generation-is-a-plugin-engine-contract.md)).

use std::pin::Pin;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::sqlite::Sqlite;
use crate::config::ServiceSettings;

/// What a call of the storage answers, at a later time.
pub type Answer<'a, T> = Pin<Box<dyn Future<Output = anyhow::Result<T>> + Send + 'a>>;

/// Names one write of an outbox, so that a repeated write has no effect.
#[derive(Debug, Clone, Copy)]
pub struct WriteId<'a> {
    /// The outbox. Its writes arrive in the order of their numbers.
    pub writer: &'a str,
    /// The number of the write, which grows with each write of the outbox.
    pub seq: u64,
    /// The first write of the outbox that may still be repeated: the storage
    /// forgets what it answered to the ones before.
    pub oldest: u64,
}

/// The answer to a claim of a key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Claim {
    /// The key is the claimant's until it releases it.
    Taken {
        /// What the claimant writes with: every earlier holder's writes are
        /// now refused.
        epoch: u64,
        /// The value, or `None` if none was written.
        value: Option<Vec<u8>>,
    },
    /// Another instance holds the key and has not released it.
    Held {
        /// Its name.
        by: String,
    },
}

/// Keeps the data that the instances of a cluster share: values by key, each
/// written with the epoch of its writer.
pub trait ServiceStorage: Send + Sync {
    /// The value of a key, or `None` if it was never written.
    fn get<'a>(&'a self, key: &'a str) -> Answer<'a, Option<Vec<u8>>>;

    /// Every key with a value that starts with `prefix`, sorted.
    fn keys<'a>(&'a self, prefix: &'a str) -> Answer<'a, Vec<String>>;

    /// Writes a value, which is not empty. It is on disk when the call
    /// returns. A write must have the stored epoch of the key, which is 0
    /// until a claim: with another one the answer is `false` and nothing
    /// changes. A write of a number that the writer has used changes nothing
    /// and answers as the first time did.
    ///
    /// An error means that nothing is known to be written: repeat the write.
    fn put<'a>(
        &'a self,
        write: WriteId<'a>,
        key: &'a str,
        epoch: u64,
        value: &'a [u8],
    ) -> Answer<'a, bool>;

    /// Makes `holder` the one holder of a key, with an epoch higher than any
    /// stored one. A key that another holder has is taken over only if `gone`
    /// says so of that holder. A key of an access list, under `access/`, has no
    /// holder: a claim of it fails.
    fn claim<'a>(
        &'a self,
        key: &'a str,
        holder: &'a str,
        gone: &'a (dyn Fn(&str) -> bool + Send + Sync),
    ) -> Answer<'a, Claim>;

    /// Ends the hold on a key, after the last write of its holder. Another
    /// epoch than the stored one is refused, as for [`Self::put`], and a
    /// repeated release answers as the first time did.
    fn release<'a>(&'a self, write: WriteId<'a>, key: &'a str, epoch: u64) -> Answer<'a, bool>;

    /// Releases the storage. Calls after it fail.
    fn close(&self) -> Answer<'_, ()>;
}

/// Opens the provider that `service.storage` names.
///
/// # Errors
///
/// Fails if no provider has the name, or it cannot open `service.path`.
pub async fn open_service_storage(
    settings: &ServiceSettings,
) -> anyhow::Result<Arc<dyn ServiceStorage>> {
    match settings.storage.as_str() {
        "sqlite:storage" => Ok(Arc::new(Sqlite::open(&settings.path).await?)),
        other => anyhow::bail!("service.storage: no storage is named {other:?}"),
    }
}
