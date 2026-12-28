//! A player dresses a mount of the provider, opens its screen or gets on it
//! ([ADR-0736](../../../../docs/adr/ADR-0736-the-provider-of-mobs-says-how-they-are-ridden.md)).

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Hand;

impl State {
    /// Returns whether the use dressed `target`, opened its screen or put the player on it.
    pub(super) fn ride_mob(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let Some(mount) = self.mount_of(target) else {
            return false;
        };
        let Some(used) = self.used_on_mob(player, target, hand, queued) else {
            return false;
        };
        // As vanilla, sneaking opens the screen instead.
        if self.body(player).stance.sneaking && self.open_mount_screen(player, target) {
            return true;
        }
        if let Some((from, item)) = &used.held
            && self.dress_by_hand(player, target, *from, item)
        {
            return true;
        }
        // A mount that is tamed by riding is got on without a saddle.
        if !self.is_saddled(target, &mount) && !mount.breaks_in {
            return false;
        }
        let held = used.held.as_ref().map(|(_, item)| item.as_str());
        let empty_or_reins = held.is_none_or(|h| mount.steer.as_deref() == Some(h));
        let may = empty_or_reins && !self.body(player).stance.sneaking;
        let hull = self.hull_of(target).filter(|_| may);
        hull.is_some_and(|hull| self.sit_on(player, target, hull, usize::from(mount.seats)))
    }
}
