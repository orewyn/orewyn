//! How long the leash of a mob or boat can be: vanilla's 12 and 6 blocks, or what a plugin
//! gave it for one holder.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// A leash longer than this breaks.
const SNAP: f64 = 12.0;
/// A leash longer than this, less the widths of both ends, pulls.
const ELASTIC: f64 = 6.0;

/// What a plugin gave the leash of one mob or boat. It holds while `holder` holds the leash.
///
/// `ponytail:` not saved, so after a restart a saved leash has vanilla's lengths until the
/// plugin gives its own again. Upgrade path: save them with the leash.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lengths {
    pub(super) holder: EntityId,
    pub(super) snap: f64,
    /// `None` never pulls.
    pub(super) elastic: Option<f64>,
}

impl State {
    /// The length at which the leash from `held` to `holder` breaks, and the one from which
    /// it pulls, if it pulls at all.
    pub(super) fn leash_limits(&self, held: EntityId, holder: EntityId) -> (f64, Option<f64>) {
        let own = self.entities.leash_lengths.get(&held);
        let own = own.filter(|l| l.holder == holder);
        own.map_or((SNAP, Some(ELASTIC)), |l| (l.snap, l.elastic))
    }

    /// Whether `holder` is near enough to hold `held`.
    pub(super) fn leash_reaches(&self, held: EntityId, holder: EntityId) -> bool {
        let (snap, _) = self.leash_limits(held, holder);
        self.leash_length(held, holder).is_some_and(|d| d <= snap)
    }

    /// Forgets the lengths of what is gone, such as a boat that broke.
    pub(super) fn drop_stale_lengths(&mut self) {
        if self.entities.leash_lengths.is_empty() {
            return;
        }
        let held = self.entities.leash_lengths.keys().copied();
        let gone: Vec<EntityId> = held.filter(|&id| self.tether(id).is_none()).collect();
        for id in gone {
            self.entities.leash_lengths.remove(&id);
        }
    }
}
