//! A player as it would be saved in this tick.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, SavedPlayer};

impl State {
    /// What a save would keep of a player; `None` for one who is not in a world.
    pub(crate) fn saved_now(&self, entity: EntityId) -> Option<SavedPlayer> {
        let (Some(world), Some(p), Some(client)) = (
            self.members.get(&entity),
            self.activity.positions.get(&entity),
            self.worlds.client_of(entity),
        ) else {
            return None;
        };
        // A dead player is saved where it died, with no health, and respawns at its next join;
        // in a hardcore world it joins as the spectator it then becomes.
        let mut mode = client.mode;
        if self.deaths.is_dead(entity) && self.is_hardcore(world) {
            mode = GameMode::Spectator;
        }
        let position = self.bedside(entity).unwrap_or_else(|| p.block());
        let (effects, absorption) = self.saved_effects(entity);
        Some(SavedPlayer {
            dimension: world.clone(),
            position,
            rotation: [p.yaw, p.pitch],
            mode,
            flying: client.abilities.flying,
            items: self.saved_items(entity),
            health: self.saved_health(entity),
            recipes: self.saved_book(entity),
            experience: self.experience(entity),
            statistics: self
                .statistics
                .get(&entity)
                .map(|s| s.lock().clone())
                .unwrap_or_default(),
            waypoint: self.waypoint_icon(entity),
            post_effects: client.post_effects,
            respawn: self.rest.respawn_point(entity).cloned().map(Box::new),
            tags: self.entities.tags.saved(entity),
            last_death: self.deaths.last(entity).cloned().map(Box::new),
            effects,
            absorption,
            food: self.saved_food(entity),
            exposure: self.saved_exposure(entity),
            shoulders: self.saved_shoulders(entity),
            attributes: self.saved_player_attributes(entity),
            root_vehicle: self.root_vehicle(entity).map(Box::new),
        })
    }
}
