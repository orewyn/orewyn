//! The game rules and the live settings, for the management protocol.

use std::collections::BTreeSet;

use crate::model::{Difficulty, ManagementReply, PlayerCommand, RuleState, Setting, SettingName};
use orewyn_shared::world::game_rules::{GameRule, RuleKind};

use crate::kernel::tick::State;

impl State {
    /// The most players at once.
    pub(crate) fn max_players(&self) -> u32 {
        self.commands.access.live().max_players()
    }

    /// The rules of the default world.
    pub(super) fn default_rules(&mut self) -> Vec<RuleState> {
        let world = self.worlds.default_world().to_owned();
        let rules = self.rules_of(&world);
        let listed = GameRule::ALL.iter().filter(|r| !r.is_experimental());
        listed
            .map(|r| RuleState::new(*r, rules.value(*r)))
            .collect()
    }

    /// Changes a rule of the default world.
    pub(super) fn update_rule(&mut self, update: &RuleState) -> ManagementReply {
        let Some(rule) = RuleState::rule_of(&update.key) else {
            return ManagementReply::Refused(format!("Unknown game rule: {}", update.key));
        };
        let world = self.worlds.default_world().to_owned();
        if let Err(e) = self.set_rule(&world, rule, update.value.into()) {
            return ManagementReply::Refused(match rule.kind() {
                RuleKind::Int { min, max, .. } => format!("{e}: it is {min} to {max}"),
                RuleKind::Bool { .. } => e.to_string(),
            });
        }
        let now = self.rules_of(&world).value(rule);
        ManagementReply::Rules(vec![RuleState::new(rule, now)])
    }

    pub(super) fn setting(&self, name: SettingName) -> ManagementReply {
        ManagementReply::Setting(self.commands.access.live().get(name))
    }

    /// Changes a setting, and what was made from it.
    pub(super) fn change_setting(&mut self, setting: Setting) -> ManagementReply {
        let live = self.commands.access.live();
        let changed = match setting {
            Setting::ViewDistance(chunks) if chunks != live.view_distance() => Some(chunks),
            _ => None,
        };
        let distance = match setting {
            Setting::SimulationDistance(chunks) if chunks != live.simulation_distance() => {
                Some(chunks)
            }
            _ => None,
        };
        let name = setting.name();
        live.set(setting);
        if let Some(chunks) = distance {
            self.set_simulation_distance(chunks);
        }
        if let Some(chunks) = changed {
            self.set_view_distance(chunks);
        }
        self.setting(name)
    }

    pub(super) fn default_difficulty(&mut self) -> ManagementReply {
        let world = self.worlds.default_world().to_owned();
        ManagementReply::Difficulty(self.difficulty_of(&world))
    }

    /// Vanilla has one difficulty: every world gets it.
    pub(super) fn set_every_difficulty(&mut self, difficulty: Difficulty) -> ManagementReply {
        let default = self.worlds.default_world().to_owned();
        let mut worlds: BTreeSet<String> = self.commands.rules.keys().cloned().collect();
        // Void and temporary worlds have no save.
        worlds.extend(self.chunks.keys().chain(self.members.values()).cloned());
        worlds.insert(default);
        for world in &worlds {
            self.set_difficulty(world, difficulty);
        }
        self.default_difficulty()
    }

    fn set_simulation_distance(&mut self, chunks: u32) {
        self.cfg.simulation_distance = chunks;
        self.play.distance_changed = true;
        self.activity.set_simulation_distance(chunks);
        let players: Vec<_> = self.clients.keys().copied().collect();
        for player in players {
            self.send_command(player, PlayerCommand::SimulationDistance(chunks));
        }
    }

    fn set_view_distance(&mut self, chunks: u32) {
        self.player_settings.view_distance = chunks;
        for world in self.chunks.values_mut() {
            world.set_view_distance(chunks);
        }
        if let Some(temporary) = &mut self.templates.settings {
            temporary.view_distance = chunks;
        }
        self.show_view_distance(chunks);
    }
}
