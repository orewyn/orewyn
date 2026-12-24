//! Reacting: handlers see the result and queue effects; they cannot change it.

use crate::plugin::EventDef;

use super::jobs::Job;
use crate::kernel::events::chain::Raise;
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::state::Core;
use crate::kernel::events::wire::{Body, Reaction};
use crate::kernel::plugin::WorldEvent;
use crate::kernel::tick::State;

impl State {
    pub(crate) fn react(&mut self, def: &EventDef, items: &[(&Core, &Resolution)]) -> Vec<Raise> {
        let mut jobs = Vec::new();
        for (i, slot) in self.slots.iter().enumerate() {
            if !slot.on || !slot.reacts(def) {
                continue;
            }
            let mine: Vec<&(&Core, &Resolution)> = items
                .iter()
                .filter(|(c, _)| slot.sees_event(def, c))
                .collect();
            if mine.is_empty() {
                continue;
            }
            let events: Vec<WorldEvent> = mine
                .iter()
                .filter_map(|(c, _)| match &c.body {
                    Body::World(w) => Some(w.clone()),
                    _ => None,
                })
                .collect();
            let reactions: Vec<Reaction> = mine
                .iter()
                .filter(|(c, _)| !matches!(c.body, Body::World(_)))
                .map(|(c, r)| Reaction {
                    event: def.id.clone(),
                    id: c.id,
                    world: c.world.clone(),
                    body: c.body.clone(),
                    fields: r.fields.clone(),
                })
                .collect();
            jobs.push(Job {
                slot: i,
                fill: Box::new(move |input| {
                    input.events = events;
                    input.react = reactions;
                }),
            });
        }
        let mut raised = Vec::new();
        for (i, result) in self.run_jobs(jobs) {
            if let Ok(out) = result {
                raised.extend(self.accept(i, out));
            }
        }
        raised
    }
}
