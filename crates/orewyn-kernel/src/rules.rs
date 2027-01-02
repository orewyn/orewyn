//! The game rules of the worlds: read from the save the first time a world needs them,
//! written when one changes, and shared by the worlds of one save
//! ([ADR-0237](../../../docs/adr/ADR-0237-the-kernel-holds-the-game-rules.md)).

use std::collections::{BTreeMap, BTreeSet};

use crate::model::rules::RulesSlot;
use crate::model::{Notice, PlayerCommand, RuleState};
use orewyn_shared::world::game_rules::{
    BoolRule, GameRule, GameRules, LIMITED_CRAFTING, PVP, RANDOM_TICK_SPEED, REDUCED_DEBUG_INFO,
    RuleError, RuleValue,
};

use crate::kernel::config::KernelConfig;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

mod split;

/// The rules that were read, by the ID of what keeps them: a world's own, or its save's.
#[derive(Debug, Default)]
pub(crate) struct WorldRules(
    BTreeMap<String, GameRules>,
    pub(crate) crate::kernel::difficulty::Difficulties,
    /// The players whose client was last told that a rule of [`TOLD`] is on, with its place
    /// there.
    BTreeSet<(EntityId, usize)>,
);

/// What tells a client whether a rule is on.
type Tell = fn(bool) -> PlayerCommand;

/// The rules that a client follows itself, and what tells it of each.
const TOLD: [(BoolRule, Tell); 2] = [
    (REDUCED_DEBUG_INFO, PlayerCommand::ReducedDebugInfo),
    (LIMITED_CRAFTING, PlayerCommand::LimitedCrafting),
];

fn id_of<'a>(slots: &'a BTreeMap<String, RulesSlot>, world: &'a str) -> &'a str {
    slots.get(world).map_or(world, |s| s.id.as_str())
}

/// The rules of a world with nothing saved: vanilla's defaults, and the random ticks of the
/// config.
fn fresh(cfg: &KernelConfig) -> GameRules {
    let mut rules = GameRules::default();
    let speed = i32::try_from(cfg.random_tick_speed).unwrap_or(i32::MAX);
    // A start value, not a change that anyone has to hear of. A number is never refused.
    let _ = rules.set(RANDOM_TICK_SPEED.rule(), RuleValue::Int(speed));
    rules
}

impl WorldRules {
    /// The rules of a world.
    pub(crate) fn of(
        &mut self,
        slots: &BTreeMap<String, RulesSlot>,
        cfg: &KernelConfig,
        world: &str,
    ) -> GameRules {
        let id = id_of(slots, world);
        if let Some(rules) = self.0.get(id) {
            return *rules;
        }
        let saved = slots.get(world).map(|s| s.saved.read()).transpose();
        let rules = saved
            .unwrap_or_else(|e| {
                tracing::warn!(
                    minecraft.world.id = %world,
                    exception.message = %e,
                    "the game rules were not read"
                );
                None
            })
            .flatten()
            .unwrap_or_else(|| fresh(cfg));
        self.0.insert(id.to_owned(), rules);
        rules
    }
}

impl WorldRules {
    /// Drops the rules and difficulty of a world that keeps its own.
    pub(crate) fn forget(&mut self, world: &str) {
        self.0.remove(world);
        self.1.forget(world);
    }

    pub(crate) fn forget_player(&mut self, player: EntityId) {
        self.2.retain(|(p, _)| *p != player);
    }
}

impl State {
    /// The game rules of a world.
    pub(crate) fn rules_of(&mut self, world: &str) -> GameRules {
        self.rules.of(&self.commands.rules, &self.cfg, world)
    }

    /// Whether `attacker` may not hurt the player `target` in `world`, because `pvp` is
    /// off there or their team has no friendly fire. Only when a player is behind it,
    /// themselves included, as in vanilla.
    pub(crate) fn pvp_forbids(
        &mut self,
        attacker: Option<EntityId>,
        target: EntityId,
        world: &str,
    ) -> bool {
        let Some(attacker) = attacker.filter(|a| self.members.contains_key(a)) else {
            return false;
        };
        let (from, to) = (self.player_name(attacker), self.player_name(target));
        !self.rules_of(world).bool(PVP) || self.worlds.team_spares(&from, &to)
    }

    /// Sets a rule of a world, saves it, and tells what follows it.
    ///
    /// # Errors
    ///
    /// The value does not fit the rule.
    pub(crate) fn set_rule(
        &mut self,
        world: &str,
        rule: GameRule,
        value: RuleValue,
    ) -> Result<(), RuleError> {
        let mut rules = self.rules_of(world);
        if rules.set(rule, value)?.is_none() {
            return Ok(());
        }
        let slot = self.commands.rules.get(world);
        if let Some(Err(e)) = slot.map(|s| s.saved.write(&rules)) {
            tracing::warn!(
                minecraft.world.id = %world,
                exception.message = %e,
                "the game rules were not saved"
            );
        }
        let id = id_of(&self.commands.rules, world).to_owned();
        self.notify_rule(world, &id, RuleState::new(rule, value));
        for (other, chunks) in &mut self.chunks {
            if id_of(&self.commands.rules, other) == id {
                chunks.set_rules(rules);
            }
        }
        self.rules.0.insert(id, rules);
        self.settings_changed(world, "rule");
        Ok(())
    }

    /// Tells management clients of a rule that changed in `world`, whose rules are `id`.
    fn notify_rule(&self, world: &str, id: &str, rule: RuleState) {
        // Vanilla's notification knows the rules of the default world only.
        if id == id_of(&self.commands.rules, self.worlds.default_world()) {
            self.notify(Notice::RuleChanged(rule.clone()));
        }
        let mut worlds = self.worlds.list();
        worlds.retain(|other| id_of(&self.commands.rules, other) == id);
        // A world that is going may have left the directory already.
        if worlds.is_empty() {
            worlds.push(world.to_owned());
        }
        self.notify(Notice::WorldRuleChanged { worlds, rule });
    }

    /// Tells each client the rules of its world that it follows itself, when one changed
    /// for it: by the rule, or by a join or a change of world. A client starts with all off.
    pub(crate) fn tick_client_rules(&mut self) {
        let members: Vec<(EntityId, String)> =
            self.members.iter().map(|(p, w)| (*p, w.clone())).collect();
        for (player, world) in members {
            let rules = self.rules_of(&world);
            for (at, (rule, tell)) in TOLD.into_iter().enumerate() {
                let on = rules.bool(rule);
                if on == self.rules.2.contains(&(player, at)) {
                    continue;
                }
                if on {
                    self.rules.2.insert((player, at));
                } else {
                    self.rules.2.remove(&(player, at));
                }
                // Left out of replay records, as the border is: it follows a saved rule.
                self.send_unrecorded(player, tell(on));
            }
        }
    }
}
