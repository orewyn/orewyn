//! The stays of a proxy's players and what waits for each one.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc, oneshot};
use tokio::task::{AbortHandle, JoinSet};
use uuid::Uuid;

use self::share::{Loaded, Shared};
use crate::model::{LoginDecision, PlayerCommand, StatusDecision};

mod share;

/// The bytes of commands that wait for one player's connection. A client that
/// falls further behind is dropped, so it holds up no other player.
pub(super) const PLAYER_BUDGET: usize = 32 * 1024 * 1024;

/// The most commands that wait for one player's connection.
pub(super) const PLAYER_COMMANDS: usize = 4096;

/// A command on its way to the edge, with its share of the player's budget.
pub(super) type Queued = (PlayerCommand, OwnedSemaphorePermit);

/// One stay of one player.
pub(super) struct Stay {
    pub(super) uuid: Uuid,
    pub(super) to_edge: mpsc::Sender<Queued>,
    pub(super) budget: Arc<Semaphore>,
    pub(super) task: AbortHandle,
    /// What the client has loaded.
    pub(super) loaded: Loaded,
}

/// A login that waits for the game instance's answer.
pub(super) struct Login {
    pub(super) reply: oneshot::Sender<LoginDecision>,
    pub(super) trace: Option<String>,
}

/// What the writing and the reading half share.
#[derive(Default)]
pub(super) struct State {
    pub(super) next: u64,
    pub(super) players: BTreeMap<Uuid, u64>,
    pub(super) stays: BTreeMap<u64, Stay>,
    pub(super) logins: BTreeMap<u64, Login>,
    /// The `traceparent` of each accepted login, until its player joins.
    pub(super) traces: BTreeMap<Uuid, String>,
    pub(super) statuses: BTreeMap<u64, oneshot::Sender<StatusDecision>>,
    /// The tasks that hand each player their commands.
    pub(super) handing: JoinSet<()>,
    shared: Shared,
}

impl State {
    /// Passes the answer to the login `id` on, and says whether the edge still
    /// waited for it.
    pub(super) fn answered(&mut self, id: u64, uuid: Uuid, decision: LoginDecision) -> bool {
        let Some(Login { reply, trace }) = self.logins.remove(&id) else {
            return false;
        };
        let allowed = decision.allows();
        let taken = reply.send(decision).is_ok();
        if allowed && taken {
            // Without a trace, what an earlier login left goes too.
            match trace {
                Some(trace) => self.traces.insert(uuid, trace),
                None => self.traces.remove(&uuid),
            };
        }
        taken
    }

    pub(super) fn number(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Ends every stay, and names those that there were.
    pub(super) fn end_all(&mut self) -> Vec<u64> {
        let sessions: Vec<u64> = self.stays.keys().copied().collect();
        for &session in &sessions {
            self.end(session);
        }
        sessions
    }

    /// Ends a stay; dropping its task closes the player's queue at the edge.
    pub(super) fn end(&mut self, session: u64) {
        if let Some(stay) = self.stays.remove(&session) {
            if self.players.get(&stay.uuid) == Some(&session) {
                self.players.remove(&stay.uuid);
            }
            // What is queued still reaches the player: a kick says why.
            drop(stay.to_edge);
        }
    }
}

pub(super) fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Queues one command for a player. `false` when their connection is too far
/// behind: the stay is over and the game instance must be told.
pub(super) fn queue(
    state: &mut State,
    session: u64,
    mut command: PlayerCommand,
    size: usize,
) -> bool {
    let Some(stay) = state.stays.get_mut(&session) else {
        return true;
    };
    state.shared.keep(&mut stay.loaded, &mut command);
    let cost = u32::try_from(size).unwrap_or(u32::MAX);
    let share = Arc::clone(&stay.budget).try_acquire_many_owned(cost);
    // A closed queue means that the connection is gone, and its leave follows.
    let full = match share {
        Ok(share) => matches!(
            stay.to_edge.try_send((command, share)),
            Err(mpsc::error::TrySendError::Full(_))
        ),
        Err(_) => true,
    };
    if full {
        tracing::warn!(user.id = %stay.uuid, "a player's connection is too slow; dropped");
        stay.task.abort();
        state.end(session);
    }
    !full
}

/// Hands one player's commands to their connection, at its pace.
pub(super) async fn hand(mut queued: mpsc::Receiver<Queued>, edge: mpsc::Sender<PlayerCommand>) {
    while let Some((command, share)) = queued.recv().await {
        if edge.send(command).await.is_err() {
            return;
        }
        drop(share);
    }
}

#[cfg(test)]
mod tests;
