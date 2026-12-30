//! The players that this game instance holds in the cluster service: claimed
//! before they join, saved while they play, released after they leave
//! ([ADR-0458](../../../../docs/adr/ADR-0458-a-game-instance-holds-its-players.md)).

mod admit;
mod store;
mod writer;

use crate::clock::Clock;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::runtime::Handle;
use tokio::sync::Notify;
use uuid::Uuid;

use super::Outbox;

/// How long a stop waits for the service to have the last writes.
const FLUSH: Duration = Duration::from_secs(5);

/// The key of a player in the service.
fn key(uuid: Uuid) -> String {
    format!("player/{uuid}")
}

/// The player of a [`key`].
fn player(key: &str) -> Option<Uuid> {
    key.strip_prefix("player/")?.parse().ok()
}

/// A player that this instance holds.
struct Hold {
    /// What it writes with.
    epoch: u64,
    /// The player file, or `None` for one who is new.
    data: Option<Vec<u8>>,
    /// Counts the changes of `data`.
    version: u64,
    /// The `version` that the outbox has.
    kept: u64,
    /// The joins that are admitted and that the kernel has not read.
    coming: u32,
    /// Whether the kernel has the player.
    here: bool,
}

impl Hold {
    /// Whether nothing of the player is here or coming, so it is released.
    const fn unused(&self) -> bool {
        !self.here && self.coming == 0
    }
}

/// How the service's bytes are read before a player is let in.
type Check = Box<dyn Fn(Uuid, &mut Option<Vec<u8>>) -> Result<(), String> + Send + Sync>;

struct Shared {
    outbox: Outbox,
    holds: Mutex<BTreeMap<Uuid, Hold>>,
    /// One claim, save or release of a player at a time.
    gates: Mutex<BTreeMap<Uuid, Arc<tokio::sync::Mutex<()>>>>,
    /// Rung when a hold has something to write. What waits is in `holds`, so
    /// nothing is lost while the outbox is full.
    changed: Notify,
    runtime: Handle,
    /// Set by the store: completes a new player and refuses data that cannot be read.
    check: std::sync::OnceLock<Check>,
    /// Set by the link listener: ends the stay of a player wanted elsewhere.
    give_up: std::sync::OnceLock<GiveUp>,
    clock: Arc<dyn Clock>,
}

type GiveUp = Box<dyn Fn(Uuid) + Send + Sync>;

/// Clones share one set of holds.
#[derive(Clone)]
pub(in crate::instance) struct PlayerHolds(Arc<Shared>);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl PlayerHolds {
    /// The holds of a game instance that has an outbox.
    pub(in crate::instance) fn of(outbox: Option<Outbox>, clock: &Arc<dyn Clock>) -> Option<Self> {
        Some(Self::new(outbox?, Arc::clone(clock)))
    }

    /// Must be called on the runtime, which writes for it.
    pub(in crate::instance) fn new(outbox: Outbox, clock: Arc<dyn Clock>) -> Self {
        let holds = Self(Arc::new(Shared {
            outbox,
            holds: Mutex::default(),
            gates: Mutex::default(),
            changed: Notify::new(),
            runtime: Handle::current(),
            check: std::sync::OnceLock::new(),
            give_up: std::sync::OnceLock::new(),
            clock,
        }));
        let writing = holds.clone();
        tokio::spawn(async move { writing.write().await });
        let recovering = holds.clone();
        tokio::spawn(async move { recovering.recover_all().await });
        holds
    }

    /// Whether players can be admitted now.
    pub(in crate::instance) fn available(&self) -> bool {
        self.0.outbox.linked()
    }

    /// Sets what ends a player's stay here. It is set once.
    pub(in crate::instance) fn on_wanted(&self, give_up: impl Fn(Uuid) + Send + Sync + 'static) {
        let _ = self.0.give_up.set(Box::new(give_up));
    }

    /// A player waits to join another instance with the key `wanted`, which
    /// this one holds. Their newest login wins, as in vanilla.
    ///
    /// The notice can be late: of a hold that has ended, while the player is
    /// back and their new stay still claims them. It arrives before the answer
    /// to that claim, so a player who is not held is left alone. Whoever waits
    /// claims again, and is heard once the player is held.
    pub(in crate::instance) fn wanted(&self, wanted: &str) {
        if let (Some(uuid), Some(give_up)) = (player(wanted), self.0.give_up.get())
            && lock(&self.0.holds).contains_key(&uuid)
        {
            give_up(uuid);
        }
    }

    fn gate(&self, uuid: Uuid) -> Arc<tokio::sync::Mutex<()>> {
        let mut gates = lock(&self.0.gates);
        // Those that nobody uses or waits for.
        gates.retain(|_, gate| Arc::strong_count(gate) > 1);
        Arc::clone(gates.entry(uuid).or_default())
    }

    /// Releases every player, after their last saves, and waits a while for
    /// the service to have them. Without a link they are sent after a restart.
    pub(in crate::instance) async fn close(&self) {
        let held: Vec<Uuid> = {
            let mut holds = lock(&self.0.holds);
            for hold in holds.values_mut() {
                (hold.here, hold.coming) = (false, 0);
            }
            holds.keys().copied().collect()
        };
        for uuid in held {
            if let Err(e) = self.settle(uuid).await {
                tracing::error!(
                    user.id = %uuid,
                    exception.message = %format_args!("{e:#}"),
                    "cannot keep the last save of a player"
                );
            }
        }
        if self.available() {
            let _ = tokio::time::timeout(FLUSH, self.0.outbox.drained()).await;
        }
    }
}

#[cfg(test)]
mod tests;
