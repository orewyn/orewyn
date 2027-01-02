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
    /// The worlds whose config names the spawn point: players appear on it, with no spread.
    pub pinned_spawns: BTreeSet<String>,
    /// How many chunks away a player sees other players.
    pub view_distance: u32,
    /// The most that a plugin can give one player.
    pub view_distance_limit: u32,
    /// The physics of each world that checks moves.
    pub physics: BTreeMap<String, Arc<dyn Physics>>,
    /// Where players are kept between visits.
    pub store: Option<Arc<dyn PlayerStore>>,
    /// Where filled maps are kept; `None` where none are.
    pub maps: Option<Arc<dyn crate::model::item::MapStore>>,
    /// Where command storage is kept; without one it lasts until the instance stops.
    pub command_storage: Option<Arc<dyn crate::model::CommandStore>>,
    /// Where the scoreboard is kept; without one it lasts until the instance stops.
    pub scoreboard: Option<Arc<dyn crate::model::scoreboard::ScoreboardStore>>,
    /// The scoreboard that the instance starts with.
    pub saved_scoreboard: crate::model::scoreboard::Scoreboard,
    /// The vanilla data that maps are shown with.
    pub map_rules: Arc<crate::model::map::MapRules>,
    /// The test instances of the data packs; `None` where no folder holds any.
    pub tests: Option<Arc<dyn crate::model::GameTests>>,
    /// The advancements, if the data has any.
    pub advancements: Option<Arc<dyn crate::model::Advancements>>,
    /// The counters that there are, so that plugins name no others; `None` without data.
    pub statistic_keys: Option<Arc<crate::model::statistics::StatIds>>,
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
            pinned_spawns: BTreeSet::new(),
            view_distance: 10,
            view_distance_limit: 16,
            physics: BTreeMap::new(),
            store: None,
            maps: None,
            command_storage: None,
            scoreboard: None,
            saved_scoreboard: crate::model::scoreboard::Scoreboard::default(),
            map_rules: Arc::default(),
            tests: None,
            advancements: None,
            statistic_keys: None,
            items: Arc::default(),
            combat: None,
        }
    }
}

impl State {
    /// The game mode that the player's world gives it, when the world sets one.
    pub(crate) fn enter_game_mode(&mut self, entity: EntityId) {
        if let Some(mode) = self.world_game_mode(entity) {
            self.give_game_mode(entity, mode);
        }
    }

    /// The game mode of a join: what the player's world sets, else `gamemode`. It is
    /// for a player who is new, and for every player with `force-gamemode`.
    pub(crate) fn join_game_mode(&mut self, entity: EntityId, known: bool) {
        let live = &self.commands.access.live().world;
        if known && !live.force_game_mode() {
            return;
        }
        let default = live.game_mode();
        let mode = self.world_game_mode(entity).unwrap_or(default);
        self.give_game_mode(entity, mode);
    }

    fn world_game_mode(&self, entity: EntityId) -> Option<GameMode> {
        let world = self.members.get(&entity)?;
        self.player_settings.game_modes.get(world).copied()
    }

    fn give_game_mode(&mut self, entity: EntityId, mode: GameMode) {
        let now = self.worlds.with_row(entity, |c| c.mode);
        // Who died in a hardcore world stays a spectator.
        if now == Some(GameMode::Spectator) && self.deaths.is_out(entity) {
            return;
        }
        if now != Some(mode) {
            self.ask_game_mode(entity, mode, crate::kernel::events::wire::ModeCause::World);
        }
    }
}
