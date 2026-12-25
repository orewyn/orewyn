//! The players that this game instance holds in the cluster service: claimed
//! before they join, saved while they play, released after they leave
//! ([ADR i1094](../../../../docs/adr/i1094-a-game-instance-holds-its-players.md)).

mod admit;
mod store;
mod writer;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::runtime::Handle;
use tokio::sync::mpsc::{self, error::TrySendError};
use uuid::Uuid;

use self::writer::Write;
use super::Outbox;

/// The writes that wait for the writer: several for each player of a full
/// instance.
const QUEUED: usize = 4096;

/// The key of a player in the service.
fn key(uuid: Uuid) -> String {
    format!("player/{uuid}")
}

/// A player that this instance holds.
struct Hold {
    /// What it writes with.
    epoch: u64,
    /// The player file, or `None` for one who is new.
    data: Option<Vec<u8>>,
    /// The joins that are admitted and that the kernel has not read.
    coming: u32,
    /// Whether the kernel has the player.
    here: bool,
}

/// How the service's bytes are read before a player is let in.
type Check = Box<dyn Fn(Uuid, &mut Option<Vec<u8>>) -> Result<(), String> + Send + Sync>;

struct Shared {
    outbox: Outbox,
    holds: Mutex<BTreeMap<Uuid, Hold>>,
    /// One claim of a player at a time.
    gates: Mutex<BTreeMap<Uuid, Arc<tokio::sync::Mutex<()>>>>,
    /// Kept in order, so that a release follows the saves and a claim follows both.
    writes: mpsc::Sender<Write>,
    runtime: Handle,
    /// Set by the store: completes a new player and refuses data that cannot be read.
    check: std::sync::OnceLock<Check>,
}

/// Clones share one set of holds.
#[derive(Clone)]
pub(in crate::instance) struct PlayerHolds(Arc<Shared>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl PlayerHolds {
    /// Must be called on the runtime, which writes for it.
    pub(in crate::instance) fn new(outbox: Outbox) -> Self {
        let (writes, queued) = mpsc::channel(QUEUED);
        tokio::spawn(writer::run(outbox.clone(), queued));
        let holds = Self(Arc::new(Shared {
            outbox,
            holds: Mutex::default(),
            gates: Mutex::default(),
            writes,
            runtime: Handle::current(),
            check: std::sync::OnceLock::new(),
        }));
        let recovering = holds.clone();
        tokio::spawn(async move { recovering.recover_all().await });
        holds
    }

    /// Whether players can be admitted now.
    pub(in crate::instance) fn available(&self) -> bool {
        self.0.outbox.linked()
    }

    /// A release is never lost: a full queue takes it later. The tick thread
    /// does not wait for it.
    fn release(&self, uuid: Uuid, epoch: u64) {
        let write = Write::Release { uuid, epoch };
        if let Err(TrySendError::Full(write)) = self.0.writes.try_send(write) {
            let writes = self.0.writes.clone();
            self.0.runtime.spawn(async move {
                // The writer ends only with the runtime.
                let _ = writes.send(write).await;
            });
        }
    }

    /// Releases the player if nothing of it is here or coming.
    fn drop_unused(&self, holds: &mut BTreeMap<Uuid, Hold>, uuid: Uuid) {
        if holds.get(&uuid).is_some_and(|h| !h.here && h.coming == 0)
            && let Some(hold) = holds.remove(&uuid)
        {
            self.release(uuid, hold.epoch);
        }
    }

    /// Releases every player, after their last saves, and waits a while for
    /// the service to have them. Without a link they are sent after a restart.
    pub(in crate::instance) async fn close(&self) {
        let held = std::mem::take(&mut *lock(&self.0.holds));
        for (uuid, hold) in held {
            self.release(uuid, hold.epoch);
        }
        writer::flush(&self.0.writes, self.available()).await;
    }
}
