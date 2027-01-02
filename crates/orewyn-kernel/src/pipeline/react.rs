//! Reacting: handlers see the result and queue effects; they cannot change it.

use crate::kernel::slot::port::PluginCall;
use orewyn_contracts::EventDef;

use super::jobs::Job;
use crate::kernel::events::chain::Raise;
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::state::Core;
use crate::kernel::events::wire::{Body, Reaction};
use crate::kernel::plugin::WorldEvent;
use crate::kernel::tick::State;

impl State {
    pub(crate) fn react(
        &mut self,
        number: usize,
        def: &EventDef,
        items: &[(&Core, &Resolution)],
    ) -> Vec<Raise> {
        let mut jobs = Vec::new();
        for &i in self.routes.reacts(number) {
            let Some(slot) = self.slots.get_mut(i) else {
                continue;
            };
            let heard: Vec<_> = items
                .iter()
                .filter(|(c, _)| slot.hears(&def.id, &c.body))
                .collect();
            if heard.is_empty() {
                continue;
            }
            let events: Vec<WorldEvent> = heard
                .iter()
                .filter_map(|(c, _)| match &c.body {
                    Body::World(w) => Some(w.clone()),
                    _ => None,
                })
                .collect();
            let reactions: Vec<Reaction> = heard
                .iter()
                .filter(|(c, _)| !matches!(c.body, Body::World(_)))
                .map(|(c, r)| Reaction {
                    event: def.id.clone(),
                    id: c.id,
                    world: c.world.as_ref().to_owned(),
                    body: c.body.clone(),
                    fields: r.fields.clone(),
                })
                .collect();
            if slot.pause.holds() {
                slot.pause.hold(reactions, events);
                continue;
            }
            jobs.push(Job {
                slot: i,
                kind: PluginCall::Tick,
                fill: Box::new(move |input| {
                    input.events = events;
                    input.react = reactions;
                }),
            });
        }
        let mut raised = Vec::new();
        for (i, result) in self.run_jobs(jobs) {
            // A call that failed has still sent what it sent.
            raised.extend(self.accept(i, result.unwrap_or_default()));
        }
        raised
    }
}
