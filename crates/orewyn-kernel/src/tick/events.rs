//! The events of a tick: raised, decided and reacted to, and what is left for the next one.

use std::sync::Arc;

use super::State;
use crate::kernel::events::WorldName;
use crate::kernel::events::chain::{Chain, New};
use crate::kernel::pipeline::Kernel;
use crate::kernel::store::EntityId;

impl State {
    /// The name of the world of a player, as an event carries it.
    pub(crate) fn world_of(&mut self, player: EntityId) -> WorldName {
        let name = self.members.get(&player).map_or("", String::as_str);
        self.world_names.share(name)
    }

    pub(super) fn run_events(&mut self) {
        let began = crate::kernel::step_times::begin();
        let first = self.raise_all();
        self.deferred = self.run_chain(first);
        self.stats.steps.add("events", began);
    }

    /// Runs the pipeline over `first` and returns what passed the generation limit.
    pub(super) fn run_chain(&mut self, first: Vec<New>) -> Vec<New> {
        let insp = Arc::clone(&self.inspector);
        let (tick, max_depth, mut next_id) = (self.tick, self.max_child_depth, self.next_event);
        let catalog = Arc::clone(&self.catalog);
        let mut driver = Kernel { st: self, catalog };
        let mut chain = Chain {
            driver: &mut driver,
            insp: &insp,
            next_id: &mut next_id,
            tick,
            max_depth,
        };
        let left = chain.run(first);
        self.next_event = next_id;
        left.into_iter()
            .map(|e| {
                let core = e.into_core();
                New {
                    event: core.event,
                    world: core.world,
                    body: core.body,
                    reply: None,
                }
            })
            .collect()
    }
}
