//! Whether plugins have to act before the next step
//! ([ADR-3982](../../../../../docs/adr/ADR-3982-a-world-runs-until-plugins-must-hear-it.md)).

use crate::kernel::tick::State;

impl State {
    /// Whether the last step of a world called a plugin, or raised an event that a plugin
    /// hears. The answer is of the worlds that the state holds: one, in a part. It reads the
    /// state's own tables, never a queue of a plugin or of the edge, which depends on the
    /// clock.
    pub(crate) fn plugins_must_act(&self) -> bool {
        self.staged.called || self.holds_events()
    }

    /// Posts to plugins what a step of a world raised.
    pub(in crate::tick) fn post_after_step(&mut self) {
        #[cfg(debug_assertions)]
        let must_act = self.plugins_must_act();
        let raised = self.raised_events();
        #[cfg(debug_assertions)]
        debug_assert!(
            must_act || raised.is_empty(),
            "a step raised {:?} and the answer was no",
            raised.first().map(|e| &e.event)
        );
        self.post(raised);
    }

    /// Whether [`State::raised_events`] would find something. Each of its sources queues only
    /// what a plugin hears, so a new source needs a line here.
    fn holds_events(&self) -> bool {
        self.holds_world_events() || self.holds_player_events()
    }

    fn holds_world_events(&self) -> bool {
        !self.pending_events.is_empty()
            || !self.pending_joins.is_empty()
            || !self.blocks.deferred.is_empty()
            || self
                .chunks
                .values()
                .any(|c| !c.live.held.changes.is_empty())
            || !self.portals.entries.is_empty()
            || !self.portals.asked.is_empty()
            || !self.weather.lightning.asked.is_empty()
            || !self.inventories.flow.out.is_empty()
            || self.tells_loot_maps()
    }

    fn holds_player_events(&self) -> bool {
        self.advancements.values().any(|a| !a.functions.is_empty())
            || !self.news.completed.is_empty()
            || !self.news.revoked.is_empty()
            || !self.news.statistics.is_empty()
            || !self.news.facts.is_empty()
            || !self.rest.asked.is_empty()
            || self.deaths.waits_for_plugins()
            || !self.changes.is_empty()
            || !self.melee.asked.is_empty()
            || !self.melee.dying.is_empty()
            || !self.melee.effect_changes.is_empty()
            || !self.actions.pending.is_empty()
            || !self.blocks.asked.new.is_empty()
            || !self.inventories.asked.new.is_empty()
            || !self.acts.new.is_empty()
            || !self.entity_acts.new.is_empty()
    }
}

#[cfg(test)]
mod tests;
