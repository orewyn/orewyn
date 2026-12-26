//! The scheduled backups of a service instance
//! ([ADR-0467](../../../../docs/adr/ADR-0467-the-service-instance-backs-up-its-storage.md)).

use std::path::PathBuf;
use std::time::Duration;

use tokio::time::{Instant, MissedTickBehavior, interval_at};
use tokio_util::sync::CancellationToken;

use crate::config::BackupSettings;
use crate::instance::backup::{create, service_source};

/// Backs up the storage of a service instance every `backup.interval` until `stop`. A service
/// instance has no ticks, so a tick counts as the 50 ms that it lasts. A copy that runs at the
/// stop is finished first.
pub(super) async fn back_up_service(
    settings: BackupSettings,
    database: PathBuf,
    stop: CancellationToken,
) {
    let every = Duration::from_millis(50) * settings.interval;
    let mut due = interval_at(Instant::now() + every, every);
    due.set_missed_tick_behavior(MissedTickBehavior::Delay);
    while stop.run_until_cancelled(due.tick()).await.is_some() {
        let (settings, source) = (settings.clone(), service_source(&database));
        let made = tokio::task::spawn_blocking(move || create(&settings, &[source])).await;
        match made.map_err(|e| e.to_string()).and_then(|made| made) {
            Ok(name) => tracing::info!(minecraft.backup.name = %name, "made a backup"),
            Err(why) => tracing::error!(exception.message = %why, "a backup failed"),
        }
    }
}
