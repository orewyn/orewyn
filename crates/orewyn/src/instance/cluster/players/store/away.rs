//! Changes of players who are away, with the service instance: the claim of the player is
//! taken for the change, or the change is refused while another instance holds them
//! ([ADR-3754](../../../../../../docs/adr/ADR-3754-plugins-read-and-change-the-data-of-players-who-are-away.md)).

use std::sync::{Arc, Condvar, Mutex};

use tokio::runtime::Handle;
use tokio::sync::{OwnedMutexGuard, mpsc};
use uuid::Uuid;

use super::{ClusterPlayers, MAX_DATA, lock};
use crate::model::AwayEdit;
use crate::model::statistics::Statistics;
use crate::storage::anvil::{player_file_nbt, player_of_nbt};

/// One change that waits for the claim.
struct Change {
    uuid: Uuid,
    edit: AwayEdit,
    /// The gate of the player, if the tick got it: then no join comes in between.
    gate: Option<OwnedMutexGuard<()>>,
}

/// How many changes are not done.
type Open = Arc<(Mutex<usize>, Condvar)>;

/// The most changes that wait at once; more are refused.
const WAITING: usize = 256;

/// The changes that wait, done one after the other in the order asked.
pub(super) struct Changes {
    queue: mpsc::Sender<Change>,
    open: Open,
}

impl Changes {
    pub(super) fn start(players: ClusterPlayers, runtime: &Handle) -> Self {
        let (queue, mut waiting) = mpsc::channel::<Change>(WAITING);
        let open = Open::default();
        let done = Arc::clone(&open);
        runtime.spawn(async move {
            while let Some(change) = waiting.recv().await {
                players.change(change.uuid, change.edit, change.gate).await;
                *lock(&done.0) -= 1;
                done.1.notify_all();
            }
        });
        Self { queue, open }
    }

    pub(super) fn add(&self, players: &ClusterPlayers, uuid: Uuid, edit: AwayEdit) {
        let gate = players.holds.gate(uuid).try_lock_owned().ok();
        *lock(&self.open.0) += 1;
        if let Err(e) = self.queue.try_send(Change { uuid, edit, gate }) {
            *lock(&self.open.0) -= 1;
            (e.into_inner().edit)(Err(
                "too many players who are away are being changed".to_owned()
            ));
        }
    }

    /// Waits a while until every change is done.
    pub(super) fn wait(&self) {
        let open = lock(&self.open.0);
        let _ = self
            .open
            .1
            .wait_timeout_while(open, super::super::FLUSH, |open| *open > 0);
    }
}

impl ClusterPlayers {
    async fn change(&self, uuid: Uuid, edit: AwayEdit, gate: Option<OwnedMutexGuard<()>>) {
        let _gate = match gate {
            Some(gate) => gate,
            None => self.holds.gate(uuid).lock_owned().await,
        };
        if let Err(why) = self.holds.borrow(uuid).await {
            edit(Err(why.to_owned()));
            return;
        }
        self.change_held(uuid, edit);
    }

    /// Changes a player that is held, under the lock of the holds, so that no join reads
    /// in between.
    pub(super) fn change_held(&self, uuid: Uuid, edit: AwayEdit) {
        let mut holds = lock(&self.holds.0.holds);
        let Some(hold) = holds.get_mut(&uuid) else {
            drop(holds);
            edit(Err(super::NOT_HELD.to_owned()));
            return;
        };
        if hold.here {
            drop(holds);
            edit(Err("the player is joining".to_owned()));
            return;
        }
        let stored = hold.data.as_deref().map(|d| player_file_nbt(d, uuid));
        let stored = stored.transpose().map_err(|e| e.to_string());
        if let Some(new) = edit(stored) {
            match self.file_of(uuid, &new) {
                Ok(file) => {
                    hold.data = Some(file);
                    hold.version += 1;
                }
                Err(e) => tracing::error!(
                    user.id = %uuid,
                    exception.message = %e,
                    "cannot change a player who is away"
                ),
            }
        }
        drop(holds);
        self.holds.0.changed.notify_one();
    }

    /// The player file of a compound, if a player can be read from it and the service
    /// takes it.
    fn file_of(&self, uuid: Uuid, nbt: &[u8]) -> Result<Vec<u8>, String> {
        let (file, data) =
            player_of_nbt(nbt, uuid, &self.items.table).map_err(|e| e.to_string())?;
        crate::instance::player_store::saved_player(data, Statistics::default())
            .ok_or("no such game type")?;
        if file.len() > MAX_DATA {
            return Err(format!("the player data is over {MAX_DATA} bytes"));
        }
        Ok(file)
    }
}
