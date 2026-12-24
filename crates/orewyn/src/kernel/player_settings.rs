//! What the kernel does with the players of each world.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::model::{Difficulty, GameMode, PlayerStore};
use orewyn_shared::world::physics::Physics;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The rules of players, from the config.
#[derive(Clone)]
pub struct PlayerSettings {
    /// The game mode that a world gives its players, for worlds that set `game-mode`.
    pub game_modes: BTreeMap<String, GameMode>,
    /// The difficulty of the worlds that set `difficulty`.
    pub difficulties: BTreeMap<String, Difficulty>,
    /// The hardcore worlds.
    pub hardcore: BTreeSet<String>,
    /// How many chunks away a player sees other players.
    pub view_distance: u32,
    /// The physics of each world that checks moves.
    pub physics: BTreeMap<String, Arc<dyn Physics>>,
    /// Where players are kept between visits.
    pub store: Option<Arc<dyn PlayerStore>>,
    /// The maps that a cartography table scales and locks; `None` where none are kept.
    pub maps: Option<Arc<dyn crate::model::item::Maps>>,
    /// The advancements, if the data has any.
    pub advancements: Option<Arc<dyn crate::model::Advancements>>,
    /// The items and recipes of the data.
    pub items: Arc<crate::model::item::ItemData>,
    /// The damage types and enchantment values of the data; without them nobody is hurt.
    pub combat: Option<Arc<crate::kernel::combat::CombatData>>,
}

impl Default for PlayerSettings {
    fn default() -> Self {
        Self {
            game_modes: BTreeMap::new(),
            difficulties: BTreeMap::new(),
            hardcore: BTreeSet::new(),
            view_distance: 10,
            physics: BTreeMap::new(),
            store: None,
            maps: None,
            advancements: None,
            items: Arc::default(),
            combat: None,
        }
    }
}

impl State {
    /// The game mode that the player's world gives it, when the world sets one.
    pub(crate) fn enter_game_mode(&mut self, entity: EntityId) {
        let mode = self
            .members
            .get(&entity)
            .and_then(|w| self.player_settings.game_modes.get(w))
            .copied();
        let now = self.worlds.client_of(entity).map(|c| c.mode);
        // Who died in a hardcore world stays a spectator.
        if now == Some(GameMode::Spectator) && self.deaths.is_out(entity) {
            return;
        }
        if let Some(mode) = mode.filter(|m| now != Some(*m)) {
            self.apply_client(entity, crate::kernel::worlds::ClientOp::GameMode(mode));
        }
    }
}
