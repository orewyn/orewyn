//! Which stay holds each player, across every link of a game instance.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use uuid::Uuid;

#[derive(Default)]
struct Held {
    next: u64,
    by_player: BTreeMap<Uuid, u64>,
}

/// The kernel knows a player by UUID alone, so a late leave of an earlier stay
/// must not reach it: on a lost link, from another proxy, or out of order. Only
/// the stay that joined last speaks for its player. Clones share one table.
#[derive(Clone, Default)]
pub(super) struct Owners(Arc<Mutex<Held>>);

impl Owners {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Makes a new stay the owner of `player`, and names it.
    pub(super) fn claim(&self, player: Uuid) -> u64 {
        let mut held = self.held();
        held.next += 1;
        let stay = held.next;
        held.by_player.insert(player, stay);
        stay
    }

    /// Whether `stay` still speaks for `player`.
    pub(super) fn owns(&self, player: Uuid, stay: u64) -> bool {
        self.held().by_player.get(&player) == Some(&stay)
    }

    /// Ends the stay; `true` if it still owned the player, who then leaves.
    pub(super) fn release(&self, player: Uuid, stay: u64) -> bool {
        let mut held = self.held();
        let owned = held.by_player.get(&player) == Some(&stay);
        if owned {
            held.by_player.remove(&player);
        }
        owned
    }
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::Owners;

    #[test]
    fn a_late_leave_of_an_earlier_stay_does_nothing() {
        let owners = Owners::default();
        let player = Uuid::from_u128(1);
        let first = owners.claim(player);
        let second = owners.claim(player);
        assert!(!owners.owns(player, first));
        assert!(!owners.release(player, first));
        assert!(owners.release(player, second));
        assert!(!owners.release(player, second));
    }
}
