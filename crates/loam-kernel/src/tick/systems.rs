//! The queries and bus messages of each plugin copy.

use crate::pipeline::jobs::Job;
use crate::tick::State;

impl State {
    /// Calls each plugin copy that has queries or bus messages, once.
    pub(super) fn run_systems(&mut self) {
        let mut jobs = Vec::new();
        for i in 0..self.slots.len() {
            let Some(slot) = self.slots.get(i) else {
                continue;
            };
            if !slot.on {
                continue;
            }
            let key = (
                slot.manifest.id.to_string(),
                slot.world.clone().unwrap_or_default(),
                slot.region.map_or(0, |r| r.0),
            );
            let has_queries = !slot.manifest.queries.is_empty();
            let messages = if slot.world.is_some() {
                self.inboxes.remove(&key).unwrap_or_default()
            } else {
                Vec::new()
            };
            if !has_queries && messages.is_empty() {
                continue;
            }
            jobs.push(Job {
                slot: i,
                fill: Box::new(move |input| input.messages = messages),
            });
        }
        for (i, result) in self.run_jobs(jobs) {
            if let Ok(out) = result {
                let raised = self.accept(i, out);
                if !raised.is_empty() {
                    self.defer_raised(i, raised);
                }
            }
        }
    }
}
