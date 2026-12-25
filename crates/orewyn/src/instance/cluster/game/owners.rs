//! Which stay holds each player, across every link of a game instance.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use super::super::protocol::PlayerCard;

#[derive(Default)]
struct Held {
    next: u64,
    by_player: BTreeMap<Uuid, Holder>,
}

/// The stay that speaks for a player.
struct Holder {
    link: u64,
    card: PlayerCard,
    /// Cancelled when a newer login ends this stay.
    replaced: CancellationToken,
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

    /// A new number, which names a link or a stay.
    pub(super) fn number(&self) -> u64 {
        let mut held = self.held();
        held.next += 1;
        held.next
    }

    /// Makes a new stay on `link` the owner of the player of `card`, names it,
    /// and says when a newer login ends it. A stay of another proxy ends so:
    /// that proxy does not know of this one.
    pub(super) fn claim(&self, link: u64, mut card: PlayerCard) -> (u64, CancellationToken) {
        let stay = self.number();
        card.stay = stay;
        let replaced = CancellationToken::new();
        let holder = Holder {
            link,
            card,
            replaced: replaced.clone(),
        };
        let old = self.held().by_player.insert(holder.card.uuid, holder);
        if let Some(old) = old.filter(|old| old.link != link) {
            old.replaced.cancel();
        }
        (stay, replaced)
    }

    /// Ends the stay of `player`, who logged in on another instance. `left`
    /// runs before any new stay of them can join.
    pub(super) fn end(&self, player: Uuid, left: impl FnOnce()) {
        let mut held = self.held();
        if let Some(old) = held.by_player.remove(&player) {
            // Before the kernel lets go, which the stay's task waits for.
            old.replaced.cancel();
            left();
        }
    }

    /// The card of a player whom another link than `link` holds.
    pub(super) fn elsewhere(&self, link: u64, player: Uuid) -> Option<PlayerCard> {
        let held = self.held();
        let holder = held.by_player.get(&player).filter(|h| h.link != link)?;
        Some(holder.card.clone())
    }

    /// The card of a player whom any link holds.
    pub(super) fn card(&self, player: Uuid) -> Option<PlayerCard> {
        let held = self.held();
        held.by_player.get(&player).map(|h| h.card.clone())
    }

    /// Whether any link holds `player`.
    pub(super) fn holds(&self, player: Uuid) -> bool {
        self.held().by_player.contains_key(&player)
    }

    /// Whether `stay` still speaks for `player`.
    pub(super) fn owns(&self, player: Uuid, stay: u64) -> bool {
        self.held()
            .by_player
            .get(&player)
            .is_some_and(|h| h.card.stay == stay)
    }

    /// Runs `join` if `stay` still speaks for `player`, with no
    /// [`Self::release`] meanwhile, so a leave comes after its join.
    pub(super) fn while_owner<R>(
        &self,
        player: Uuid,
        stay: u64,
        join: impl FnOnce() -> R,
    ) -> Option<R> {
        let held = self.held();
        let owns = held
            .by_player
            .get(&player)
            .is_some_and(|h| h.card.stay == stay);
        owns.then(join)
    }

    /// Ends the stay; `true` if it still owned the player, who then leaves.
    pub(super) fn release(&self, player: Uuid, stay: u64) -> bool {
        let mut held = self.held();
        let owned = held
            .by_player
            .get(&player)
            .is_some_and(|h| h.card.stay == stay);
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
    use crate::instance::cluster::protocol::PlayerCard;

    fn card(uuid: Uuid) -> PlayerCard {
        PlayerCard {
            stay: 0,
            uuid,
            name: "alex".to_owned(),
            properties: Vec::new(),
            skin_parts: 0,
        }
    }

    #[test]
    fn a_late_leave_of_an_earlier_stay_does_nothing() {
        let owners = Owners::default();
        let player = Uuid::from_u128(1);
        let (first, replaced) = owners.claim(1, card(player));
        let (second, newer) = owners.claim(2, card(player));
        assert!(replaced.is_cancelled());
        assert!(!newer.is_cancelled());
        assert_eq!(owners.elsewhere(1, player).map(|c| c.stay), Some(second));
        assert_eq!(owners.elsewhere(2, player), None);
        assert!(!owners.owns(player, first));
        assert!(!owners.release(player, first));
        assert!(owners.release(player, second));
        assert!(!owners.release(player, second));
    }

    #[test]
    fn a_login_elsewhere_ends_the_stay_once() {
        let owners = Owners::default();
        let player = Uuid::from_u128(1);
        // A proxy ends its own earlier connection itself.
        let (_, earlier) = owners.claim(1, card(player));
        let (stay, replaced) = owners.claim(1, card(player));
        assert!(!earlier.is_cancelled());
        let mut left = 0;
        owners.end(player, || left += 1);
        owners.end(player, || left += 1);
        assert_eq!(left, 1);
        assert!(replaced.is_cancelled());
        assert!(!owners.owns(player, stay));
    }
}
