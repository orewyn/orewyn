//! The native form of the engine contract `orewyn:service-storage`.

use std::pin::Pin;
use std::sync::Arc;

use super::sqlite::Sqlite;
use crate::config::ServiceSettings;

/// What a call of the storage answers, at a later time.
pub type Answer<'a, T> = Pin<Box<dyn Future<Output = anyhow::Result<T>> + Send + 'a>>;

/// Keeps the data that the instances of a cluster share: values by key, each
/// written with the epoch of its writer.
pub trait ServiceStorage: Send + Sync {
    /// The value of a key, or `None` if it was never written.
    fn get<'a>(&'a self, key: &'a str) -> Answer<'a, Option<Vec<u8>>>;

    /// Writes a value, which is not empty. It is on disk when the call
    /// returns. A write with an older epoch than the stored one fails and
    /// changes nothing; the same write twice has the effect of one.
    fn put<'a>(&'a self, key: &'a str, epoch: u64, value: &'a [u8]) -> Answer<'a, ()>;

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
