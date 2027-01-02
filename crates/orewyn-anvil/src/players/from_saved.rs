//! A player of the running world as its file holds it.

use super::PlayerData;
use crate::model::{GameMode, SavedPlayer};

impl PlayerData {
    /// The game modes by vanilla's number.
    pub const MODES: [GameMode; 4] = [
        GameMode::Survival,
        GameMode::Creative,
        GameMode::Adventure,
        GameMode::Spectator,
    ];

    /// What a file holds of a player.
    #[must_use]
    pub fn of(p: &SavedPlayer) -> Self {
        let game_type = Self::MODES.iter().position(|m| *m == p.mode).unwrap_or(0);
        Self {
            dimension: p.dimension.clone(),
            position: p.position,
            rotation: p.rotation,
            game_type: i32::try_from(game_type).unwrap_or(0),
            flying: p.flying,
            items: p.items.clone(),
            health: p.health,
            experience: p.experience,
            recipes: p.recipes.clone(),
            waypoint: p.waypoint.clone(),
            respawn: p.respawn.as_deref().cloned(),
            tags: p.tags.clone(),
            post_effects: p.post_effects.clone(),
            last_death: p.last_death.as_deref().cloned(),
            effects: p.effects.clone(),
            absorption: p.absorption,
            food: p.food,
            exposure: p.exposure,
            shoulders: p.shoulders.clone(),
            attributes: p.attributes.clone(),
            root_vehicle: p.root_vehicle.as_deref().cloned(),
        }
    }
}
