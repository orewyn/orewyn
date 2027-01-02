//! The changes of players who are away, on the thread of the player files
//! ([ADR-3754](../../../../../../docs/adr/ADR-3754-plugins-read-and-change-the-data-of-players-who-are-away.md)).

use std::collections::BTreeSet;
use std::sync::Mutex;
use std::sync::atomic::Ordering;

use uuid::Uuid;

use super::{Part, Queued, Work, lock};
use crate::model::{AwayEdit, PlayerStore};

const UNSAVED: &str = "the last save of the player is not written yet";

/// Runs the change of a player who is away. A change that fails is not kept.
pub(super) fn change_away(
    inner: &dyn PlayerStore,
    unsaved: &Mutex<BTreeSet<Uuid>>,
    uuid: Uuid,
    edit: AwayEdit,
) {
    // The save that is kept would write over the change.
    if lock(unsaved).contains(&uuid) {
        edit(Err(UNSAVED.to_owned()));
    } else if let Err(e) = inner.edit_away(uuid, edit) {
        tracing::error!(user.id = %uuid, exception.message = %e, "cannot change a player who is away");
    }
}

impl Queued {
    /// Asks the thread to run `edit`, after everything asked before.
    pub(super) fn change(&self, uuid: Uuid, edit: AwayEdit) {
        // What was read ahead for a login would not have the change.
        self.coming_loads().remove(&uuid);
        let seq = self.asked.fetch_add(1, Ordering::Relaxed);
        lock(&self.away).insert(uuid, seq);
        let work = Work::Away(Mutex::new(Some(edit)));
        self.queue.put((uuid, Part::Away(seq)), work);
    }

    /// Whether a change of the player who is away still waits or runs.
    pub(super) fn changing(&self, uuid: Uuid) -> bool {
        let seq = lock(&self.away).get(&uuid).copied();
        seq.is_some_and(|seq| self.queue.pending(&(uuid, Part::Away(seq))).is_some())
    }

    /// Waits until the changes asked while the player was away are done.
    pub(super) fn settle_away(&self, uuid: Uuid) {
        let seq = lock(&self.away).remove(&uuid);
        if let Some(seq) = seq {
            self.queue.wait(&(uuid, Part::Away(seq)));
        }
    }
}
