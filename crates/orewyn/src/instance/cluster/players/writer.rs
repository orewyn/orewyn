//! What goes to the outbox for the held players: each save before the release,
//! tried again until the outbox takes it.

use crate::clock;
use std::time::Duration;

use uuid::Uuid;

use super::{PlayerHolds, key, lock};
use crate::instance::cluster::Delivery;

/// The first and the longest wait before a refused write is tried again.
const RETRY: (Duration, Duration) = (Duration::from_millis(200), Duration::from_secs(10));

/// Warns when the service refused a write: another instance has the player.
async fn watch(uuid: Uuid, delivery: Delivery) {
    if matches!(delivery.written().await, Ok(false)) {
        tracing::warn!(user.id = %uuid, "a player's data was not saved: another instance holds it");
    }
}

impl PlayerHolds {
    /// Writes what the holds have, for as long as the runtime runs.
    #[allow(clippy::infinite_loop, reason = "it ends with the runtime")]
    pub(super) async fn write(&self) {
        let mut wait = None;
        loop {
            match wait {
                None => self.0.changed.notified().await,
                Some(wait) => clock::sleep(wait).await,
            }
            let mut failed = false;
            for uuid in self.waiting() {
                if let Err(e) = self.settle(uuid).await {
                    tracing::error!(
                        user.id = %uuid,
                        exception.message = %format_args!("{e:#}"),
                        "cannot keep a write of a player"
                    );
                    failed = true;
                }
            }
            let longer = wait.map_or(RETRY.0, |w: Duration| (w * 2).min(RETRY.1));
            wait = failed.then_some(longer);
        }
    }

    /// The players with a save or a release to write.
    fn waiting(&self) -> Vec<Uuid> {
        let holds = lock(&self.0.holds);
        let waiting = holds
            .iter()
            .filter(|(_, h)| h.version != h.kept || h.unused());
        waiting.map(|(uuid, _)| *uuid).collect()
    }

    /// Puts the last save of a player in the outbox, and then the release if
    /// nothing uses the player.
    pub(super) async fn settle(&self, uuid: Uuid) -> anyhow::Result<()> {
        let gate = self.gate(uuid);
        let _held = gate.lock().await;
        loop {
            let save = {
                let holds = lock(&self.0.holds);
                let Some(hold) = holds.get(&uuid) else {
                    return Ok(());
                };
                let changed = hold.version != hold.kept;
                let data = hold.data.clone().filter(|_| changed);
                match data {
                    Some(data) => Ok((hold.epoch, hold.version, data)),
                    None if hold.unused() => Err(hold.epoch),
                    None => return Ok(()),
                }
            };
            match save {
                Ok((epoch, version, data)) => {
                    let delivery = self.0.outbox.put(&key(uuid), epoch, &data).await?;
                    tokio::spawn(watch(uuid, delivery));
                    if let Some(hold) = lock(&self.0.holds).get_mut(&uuid) {
                        hold.kept = version;
                    }
                }
                Err(epoch) => {
                    self.release(uuid, epoch).await?;
                    lock(&self.0.holds).remove(&uuid);
                    return Ok(());
                }
            }
        }
    }

    /// Queues the release of a player and forgets that it was held.
    pub(super) async fn release(&self, uuid: Uuid, epoch: u64) -> anyhow::Result<()> {
        let delivery = self.0.outbox.release(&key(uuid), epoch).await?;
        tokio::spawn(watch(uuid, delivery));
        self.0.outbox.drop_hold(&key(uuid)).await
    }
}
