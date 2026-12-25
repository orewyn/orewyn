//! What a player holds when they use a mob that they can reach.

use super::living_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Hand};

/// A use of a mob that nothing outside steers.
pub(super) struct Used {
    pub world: String,
    /// Its type, without `minecraft:`.
    pub kind: &'static str,
    /// The inventory slot of the hand, and what is in it.
    pub slot: usize,
    pub item: Option<String>,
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
        self.sync_held(player);
        let selected = queued.unwrap_or_else(|| self.inventory(player).selected);
        let slot = match hand {
            Hand::Main => 36 + usize::from(selected),
            Hand::Off => 45,
        };
        let held = self.inventory(player).own.get(slot);
        let item = held.and_then(Option::as_ref).map(|s| s.kind.name.clone());
        let e = self.entities.all.get(&target)?;
        let own = e.steered || e.owner.is_some() || e.wounds.is_dying();
        if self.members.get(&player) != Some(&e.world) || own {
            return None;
        }
        let kind = e.kind.info()?.name;
        let scale = if e.life.is_baby() { 0.5 } else { 1.0 };
        let (width, height, _) = living_size(kind)?;
        let [width, height] = [width, height].map(|v| f64::from(v) * scale);
        let world = e.world.clone();
        self.reaches_box(player, e.position, width, height)
            .then_some(Used {
                world,
                kind,
                slot,
                item,
            })
    }
}
