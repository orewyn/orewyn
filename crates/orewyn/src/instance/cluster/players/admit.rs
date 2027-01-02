//! Claiming a player before it joins, and giving up what a crash or a lost
//! answer left held.

use crate::clock;
use std::time::Duration;

use uuid::Uuid;

use super::{Hold, PlayerHolds, key, lock, player};
use crate::instance::cluster::Claim;

/// How long a join waits for the instance that holds the player: longer than
/// the service waits before it takes a lost instance's keys.
const WAIT: Duration = Duration::from_secs(40);

/// The first and the longest wait between two claims of a held player.
const RETRY: (Duration, Duration) = (Duration::from_millis(50), Duration::from_secs(1));

/// Why a player who is away cannot be changed, as plugins are told.
const HELD_ELSEWHERE: &str = "another instance holds the player";
const NO_SERVICE: &str = "the cluster service is away";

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
            if let Some(hold) = lock(&self.holds.0.holds).get_mut(&self.uuid) {
                hold.coming = hold.coming.saturating_sub(1);
            }
            self.holds.0.changed.notify_one();
        }
    }
}

/// A claim on its way. Dropped before it has a hold, because it failed or the
/// player left, it may still have been made: claim again, then release.
struct Claiming {
    holds: PlayerHolds,
    uuid: Uuid,
    kept: bool,
}

impl Drop for Claiming {
    fn drop(&mut self) {
        if !self.kept {
            let (holds, uuid) = (self.holds.clone(), self.uuid);
            let recover = async move { holds.recover(uuid).await };
            self.holds.0.runtime.spawn(recover);
        }
    }
}

impl PlayerHolds {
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
        let _held = gate.lock().await;
        if !self.again(uuid) {
            let mut claiming = Claiming {
                holds: self.clone(),
                uuid,
                kept: false,
            };
            self.take(uuid).await?;
            claiming.kept = true;
        }
        Ok(Admission {
            holds: self.clone(),
            uuid,
            joined: false,
        })
    }

    /// Claims a player who is away, to change them, without asking whoever holds them to
    /// give them up. The writer releases them after the change. The caller holds the gate.
    pub(super) async fn borrow(&self, uuid: Uuid) -> Result<(), &'static str> {
        if lock(&self.0.holds).contains_key(&uuid) {
            return Ok(());
        }
        let mut claiming = Claiming {
            holds: self.clone(),
            uuid,
            kept: false,
        };
        if self.0.outbox.note_hold(&key(uuid)).await.is_err() {
            return Err(NO_SERVICE);
        }
        match self.0.outbox.claim(&key(uuid)).await {
            Ok(Claim::Taken { epoch, value }) => self.keep(uuid, epoch, value)?,
            Ok(Claim::Held { .. }) => return Err(HELD_ELSEWHERE),
            Err(_) => return Err(NO_SERVICE),
        }
        claiming.kept = true;
        if let Some(hold) = lock(&self.0.holds).get_mut(&uuid) {
            hold.coming = 0;
        }
        Ok(())
    }

    async fn take(&self, uuid: Uuid) -> Result<(), &'static str> {
        // A hold that is not on disk would outlast a crash.
        if let Err(e) = self.0.outbox.note_hold(&key(uuid)).await {
            tracing::error!(
                user.id = %uuid,
                exception.message = %format_args!("{e:#}"),
                "cannot note a held player"
            );
            return Err(AWAY);
        }
        let deadline = self.0.clock.now() + WAIT;
        let mut wait = RETRY.0;
        loop {
            match self.0.outbox.claim_to_join(&key(uuid)).await {
                Ok(Claim::Taken { epoch, value }) => return self.keep(uuid, epoch, value),
                Ok(Claim::Held { by }) if self.0.clock.now() >= deadline => {
                    tracing::warn!(
                        user.id = %uuid,
                        service.peer.name = %by,
                        "a player is held and cannot join"
                    );
                    return Err(ELSEWHERE);
                }
                Ok(Claim::Held { .. }) => clock::sleep(wait).await,
                Err(e) => {
                    tracing::warn!(
                        user.id = %uuid,
                        exception.message = %format_args!("{e:#}"),
                        "cannot claim a player"
                    );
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
            tracing::error!(user.id = %uuid, exception.message = %e, "cannot read the player data");
            return Err(UNREADABLE);
        }
        let hold = Hold {
            epoch,
            data,
            version: 0,
            kept: 0,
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
            Err(e) => {
                return tracing::error!(exception.message = %format_args!("{e:#}"), "cannot read the held players");
            }
        };
        for key in noted {
            if let Some(uuid) = player(&key) {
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
                match self.give_back(uuid).await {
                    Ok(()) => return,
                    Err(e) => {
                        tracing::debug!(
                            user.id = %uuid,
                            exception.message = %format_args!("{e:#}"),
                            "a player is not given back yet"
                        );
                    }
                }
            }
            clock::sleep(wait).await;
            wait = (wait * 2).min(RETRY.1);
        }
    }
}

impl PlayerHolds {
    async fn give_back(&self, uuid: Uuid) -> anyhow::Result<()> {
        match self.0.outbox.claim(&key(uuid)).await? {
            Claim::Taken { epoch, .. } => self.release(uuid, epoch).await,
            // Another instance took it over: nothing is held here.
            Claim::Held { .. } => self.0.outbox.drop_hold(&key(uuid)).await,
        }
    }
}
