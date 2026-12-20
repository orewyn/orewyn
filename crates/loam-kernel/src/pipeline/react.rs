//! Reacting: handlers see the result and queue effects; they cannot change it.

use loam_plugin::EventDef;

use crate::events::chain::Raise;
use crate::events::resolve::Resolution;
use crate::events::state::Core;
use crate::events::wire::{Body, Reaction};
use crate::plugin::WorldEvent;
use crate::tick::State;

impl State {
    pub(crate) fn react(&mut self, def: &EventDef, items: &[(&Core, &Resolution)]) -> Vec<Raise> {
        let mut raised = Vec::new();
        for i in 0..self.slots.len() {
            let Some(slot) = self.slots.get(i) else {
                continue;
            };
            if !slot.on || !slot.reacts(def) {
                continue;
            }
            let mine: Vec<&(&Core, &Resolution)> = items
                .iter()
                .filter(|(c, _)| slot.sees_event(def, &c.world))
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
            let result = self.call_with(i, |input| {
                input.events = events;
                input.react = reactions;
            });
            if let Ok(out) = result {
                raised.extend(self.accept(i, out));
            }
        }
        raised
    }
}
