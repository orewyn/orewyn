//! Claiming a player before it joins, and giving up what a crash or a lost
//! answer left held.

use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;
use uuid::Uuid;

use super::writer::Write;
use super::{Hold, PlayerHolds, key, lock};
use crate::instance::cluster::Claim;

/// How long a join waits for the instance that holds the player: longer than
/// the service waits before it takes a lost instance's keys.
const WAIT: Duration = Duration::from_secs(40);

/// The first and the longest wait between two claims of a held player.
const RETRY: (Duration, Duration) = (Duration::from_millis(50), Duration::from_secs(1));

const AWAY: &str = "Your player data is unavailable: the cluster service is away. Try again.";
const ELSEWHERE: &str = "Your player data is still in use on another instance. Try again.";
const UNREADABLE: &str = "Your player data cannot be read. Ask an operator.";

/// A player who is claimed and has not joined. Dropped, it is given up.
pub(in crate::instance) struct Admission {
    holds: PlayerHolds,
    uuid: Uuid,
    joined: bool,
}

impl Admission {
    /// The player goes to the kernel, which reads it from the store.
    pub(in crate::instance) fn joined(mut self) {
        self.joined = true;
    }
}

impl Drop for Admission {
    fn drop(&mut self) {
        if !self.joined {
            let mut holds = lock(&self.holds.0.holds);
            if let Some(hold) = holds.get_mut(&self.uuid) {
                hold.coming = hold.coming.saturating_sub(1);
            }
            self.holds.drop_unused(&mut holds, self.uuid);
        }
    }
}

impl PlayerHolds {
    fn gate(&self, uuid: Uuid) -> Arc<tokio::sync::Mutex<()>> {
        let mut gates = lock(&self.0.gates);
        // Those that nobody uses or waits for.
        gates.retain(|_, gate| Arc::strong_count(gate) > 1);
        Arc::clone(gates.entry(uuid).or_default())
    }

    /// Counts one more join of a player that is held already.
    fn again(&self, uuid: Uuid) -> bool {
        let mut holds = lock(&self.0.holds);
        let hold = holds.get_mut(&uuid);
        hold.map(|h| h.coming += 1).is_some()
    }

    /// Claims a player for a join.
    ///
    /// # Errors
    ///
    /// Why the player cannot join, as they are told.
    pub(in crate::instance) async fn admit(&self, uuid: Uuid) -> Result<Admission, &'static str> {
        let gate = self.gate(uuid);
        let held = gate.lock().await;
        let admission = || Admission {
            holds: self.clone(),
            uuid,
            joined: false,
        };
        if self.again(uuid) {
            return Ok(admission());
        }
        let taken = self.take(uuid).await;
        drop(held);
        match taken {
            Ok(()) => Ok(admission()),
            Err(why) => {
                // The claim may have been made: claim again, then release.
                let holds = self.clone();
                tokio::spawn(async move { holds.recover(uuid).await });
                Err(why)
            }
        }
    }

    async fn take(&self, uuid: Uuid) -> Result<(), &'static str> {
        let (noted, done) = tokio::sync::oneshot::channel();
        let note = Write::Note { uuid, noted };
        self.0.writes.send(note).await.map_err(|_| AWAY)?;
        // A hold that is not on disk would outlast a crash.
        done.await.map_err(|_| AWAY)?;
        let deadline = Instant::now() + WAIT;
        let mut wait = RETRY.0;
        loop {
            match self.0.outbox.claim(&key(uuid)).await {
                Ok(Claim::Taken { epoch, value }) => return self.keep(uuid, epoch, value),
                Ok(Claim::Held { by }) if Instant::now() >= deadline => {
                    tracing::warn!(%uuid, holder = %by, "a player is held and cannot join");
                    return Err(ELSEWHERE);
                }
                Ok(Claim::Held { .. }) => tokio::time::sleep(wait).await,
                Err(e) => {
                    tracing::warn!(%uuid, "cannot claim a player: {e:#}");
                    return Err(AWAY);
                }
            }
            wait = (wait * 2).min(RETRY.1);
        }
    }

    fn keep(&self, uuid: Uuid, epoch: u64, mut data: Option<Vec<u8>>) -> Result<(), &'static str> {
        if let Some(check) = self.0.check.get()
            && let Err(e) = check(uuid, &mut data)
        {
            tracing::error!(%uuid, "cannot read the player data: {e}");
            return Err(UNREADABLE);
        }
        let hold = Hold {
            epoch,
            data,
            coming: 1,
            here: false,
        };
        lock(&self.0.holds).insert(uuid, hold);
        Ok(())
    }

    /// Gives back what was noted before this start.
    pub(super) async fn recover_all(&self) {
        let noted = match self.0.outbox.noted_holds().await {
            Ok(noted) => noted,
            Err(e) => return tracing::error!("cannot read the held players: {e:#}"),
        };
        for key in noted {
            let uuid = key.strip_prefix("player/").and_then(|u| u.parse().ok());
            if let Some(uuid) = uuid {
                let holds = self.clone();
                tokio::spawn(async move { holds.recover(uuid).await });
            }
        }
    }

    /// Claims a player that nothing here uses and releases it, once the
    /// service answers. A join meanwhile takes over.
    async fn recover(&self, uuid: Uuid) {
        let mut wait = RETRY.0;
        loop {
            {
                let gate = self.gate(uuid);
                let _held = gate.lock().await;
                if lock(&self.0.holds).contains_key(&uuid) {
                    return;
                }
                match self.0.outbox.claim(&key(uuid)).await {
                    Ok(Claim::Taken { epoch, .. }) => return self.release(uuid, epoch),
                    // Another instance took it over: nothing is held here.
                    Ok(Claim::Held { .. }) => {
                        let _ = self.0.writes.send(Write::Forget { uuid }).await;
                        return;
                    }
                    Err(e) => tracing::debug!(%uuid, "a player is not given back yet: {e:#}"),
                }
            }
            tokio::time::sleep(wait).await;
            wait = (wait * 2).min(RETRY.1);
        }
    }
}
