//! The loaded worlds and their game rules, for the management protocol.

use crate::model::management::{ClockReading, SeenWeather, WorldStatus};
use crate::model::{ManagementReply, RuleState};
use orewyn_shared::world::game_rules::{GameRule, RuleKind};

use crate::kernel::chunks::WorldChunks;
use crate::kernel::tick::State;

impl State {
    pub(super) fn world_statuses(&mut self) -> Vec<WorldStatus> {
        let worlds = self.worlds.list();
        worlds.into_iter().map(|id| self.world_status(id)).collect()
    }

    fn world_status(&mut self, id: String) -> WorldStatus {
        let chunks = self.chunks.get(&id);
        let dimension = chunks.map(|c| c.settings.dimension_type.clone());
        let loaded_chunks = chunks.map_or(0, WorldChunks::len);
        let levels = self.weather_levels(&id);
        let weather = match (levels.is_thundering(), levels.is_raining()) {
            (true, _) => SeenWeather::Thunder,
            (false, true) => SeenWeather::Rain,
            (false, false) => SeenWeather::Clear,
        };
        let time = *self.time_of(&id);
        WorldStatus {
            dimension,
            players: self.members.values().filter(|w| **w == id).count(),
            loaded_chunks,
            time: ClockReading {
                game: time.game,
                day: time.day,
            },
            weather,
            difficulty: self.difficulty_of(&id),
            id,
        }
    }

    /// The rules of the default world.
    pub(super) fn default_rules(&mut self) -> Vec<RuleState> {
        let world = self.worlds.default_world().to_owned();
        self.listed_rules(&world)
    }

    fn listed_rules(&mut self, world: &str) -> Vec<RuleState> {
        let rules = self.rules_of(world);
        let listed = GameRule::ALL.iter().filter(|r| !r.is_experimental());
        listed
            .map(|r| RuleState::new(*r, rules.value(*r)))
            .collect()
    }

    /// The rules of a world that a client names.
    pub(super) fn world_rules(&mut self, world: &str) -> ManagementReply {
        match self.unknown(world) {
            Some(refused) => refused,
            None => ManagementReply::Rules(self.listed_rules(world)),
        }
    }

    /// Changes a rule of the default world.
    pub(super) fn update_rule(&mut self, update: &RuleState) -> ManagementReply {
        let world = self.worlds.default_world().to_owned();
        self.change_rule(&world, update)
    }

    /// Changes a rule of a world that a client names.
    pub(super) fn update_world_rule(&mut self, world: &str, update: &RuleState) -> ManagementReply {
        match self.unknown(world) {
            Some(refused) => refused,
            None => self.change_rule(world, update),
        }
    }

    /// The refusal of a world that is not loaded.
    fn unknown(&self, world: &str) -> Option<ManagementReply> {
        let loaded = self.worlds.row(world).is_some();
        (!loaded).then(|| ManagementReply::Refused(format!("Unknown world: {world}")))
    }

    fn change_rule(&mut self, world: &str, update: &RuleState) -> ManagementReply {
        let Some(rule) = RuleState::rule_of(&update.key) else {
            return ManagementReply::Refused(format!("Unknown game rule: {}", update.key));
        };
        if let Err(e) = self.set_rule(world, rule, update.value.into()) {
            return ManagementReply::Refused(match rule.kind() {
                RuleKind::Int { min, max, .. } => format!("{e}: it is {min} to {max}"),
                RuleKind::Bool { .. } => e.to_string(),
            });
        }
        let now = self.rules_of(world).value(rule);
        ManagementReply::Rules(vec![RuleState::new(rule, now)])
    }
}
