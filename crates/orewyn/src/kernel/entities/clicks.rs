//! What a click leaves on an interaction entity of a world, as vanilla keeps the player
//! of the last attack and the last use.

use orewyn_shared::world::physics::Aabb;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;

/// How far from the eyes a player reaches an entity, and one in creative mode.
const REACH: f64 = 3.0;
const CREATIVE_REACH: f64 = 5.0;

impl State {
    /// Notes that a player hit (`attack`) or used an interaction entity within reach.
    ///
    /// `ponytail:` an interaction that a plugin or a command spawned has no vanilla NBT and
    /// keeps no click until it was saved
    /// and loaded again. Upgrade path: the two compounds as fields of the entity.
    pub(crate) fn note_click(&mut self, player: EntityId, target: u64, attack: bool) {
        let id = EntityId(target);
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let interaction = e.kind.info().is_some_and(|k| k.name == "interaction");
        if !interaction
            || self.members.get(&player) != Some(e.world())
            || self.mode_of(player) == GameMode::Spectator
        {
            return;
        }
        let size = super::sizes::target_size("interaction", e);
        let Some((width, height)) = size else { return };
        let reach = if self.mode_of(player) == GameMode::Creative {
            CREATIVE_REACH
        } else {
            REACH
        };
        let near = if attack {
            self.attack_reaches(player, Aabb::of_entity(e.position, width, height))
        } else {
            self.reaches_box_within(reach, player, e.position, width, height)
        };
        if !near {
            return;
        }
        let items = self.worlds.item_data().ok();
        let Some(format) = items.and_then(|i| i.format.clone()) else {
            return;
        };
        let mut players = self.players.iter();
        let Some((&uuid, _)) = players.find(|&(_, &p)| p == player) else {
            return;
        };
        let time = self
            .chunks
            .get(e.world())
            .map_or(0, |c| c.now().cast_unsigned());
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        if let Some(kept) = e.kept.as_mut().filter(|k| !k.nbt.is_empty()) {
            kept.nbt = format.clicked(&kept.nbt, attack, uuid, time);
        }
    }
}
