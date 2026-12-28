//! A use of a mob that the player can reach, and what they hold.

use super::wounds::mob_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Hand};
use orewyn_shared::world::physics::Aabb;

/// A use of a mob that nothing outside steers.
pub(super) struct Used {
    pub world: String,
    /// Its type, without `minecraft:`.
    pub kind: &'static str,
    /// The inventory slot of the hand and the item in it; `None` for an empty hand.
    pub held: Option<(usize, String)>,
}

impl State {
    /// `queued` is the hotbar slot of a use that waited for the plugins.
    pub(super) fn used_on_mob(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> Option<Used> {
        if self.mode_of(player) == GameMode::Spectator {
            return None;
        }
        let held = self.used_item(player, hand, queued);
        let e = self.entities.all.get(&target)?;
        let own = e.steered || e.owner.is_some() || e.wounds.is_doomed();
        if self.members.get(&player) != Some(e.world()) || own {
            return None;
        }
        let kind = e.kind.info()?.name;
        let (width, height) = mob_size(e)?;
        let world = e.world().clone();
        self.use_reaches(player, Aabb::of_entity(e.position, width, height))
            .then_some(Used { world, kind, held })
    }
}
