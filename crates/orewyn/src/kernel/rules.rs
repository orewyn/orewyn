//! The game rules of the worlds: read from the save the first time a world needs them,
//! written when one changes, and shared by the worlds of one save
//! ([ADR 0663](../../../docs/adr/0663-the-kernel-holds-the-game-rules.md)).

use std::collections::BTreeMap;

use crate::model::rules::RulesSlot;
use crate::model::{Notice, RuleState};
use orewyn_shared::world::game_rules::{
    GameRule, GameRules, RANDOM_TICK_SPEED, RuleError, RuleValue,
};

use crate::kernel::config::KernelConfig;
use crate::kernel::tick::State;

/// The rules that were read, by the ID of what keeps them: a world's own, or its save's.
#[derive(Debug, Default)]
pub(crate) struct WorldRules(
    BTreeMap<String, GameRules>,
    pub(crate) crate::kernel::difficulty::Difficulties,
);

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
                tracing::warn!("the game rules of `{world}` were not read: {e}");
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
}

impl State {
    /// The game rules of a world.
    pub(crate) fn rules_of(&mut self, world: &str) -> GameRules {
        self.rules.of(&self.commands.rules, &self.cfg, world)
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
            tracing::warn!("the game rules of `{world}` were not saved: {e}");
        }
        let id = id_of(&self.commands.rules, world).to_owned();
        // Management clients know the rules of the default world only.
        if id == id_of(&self.commands.rules, self.worlds.default_world()) {
            self.notify(Notice::RuleChanged(RuleState::new(rule, value)));
        }
        for (other, chunks) in &mut self.chunks {
            if id_of(&self.commands.rules, other) == id {
                chunks.set_rules(rules);
            }
        }
        self.rules.0.insert(id, rules);
        // `advance_time` changes how fast a client counts.
        self.clocks.show_again();
        self.settings_changed(world, "rule");
        Ok(())
    }
}
