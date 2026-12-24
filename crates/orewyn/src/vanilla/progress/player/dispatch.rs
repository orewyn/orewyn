//! Feeding trigger events to a player.

use super::Progress;
use crate::vanilla::progress::catalogue::{AdvIdx, CritIdx};
use crate::vanilla::progress::predicate::{External, Verdict};
use crate::vanilla::progress::{Catalogue, Fact, Timestamp, TriggerEvent};

/// What one event did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Criteria obtained by this event.
    pub granted: Vec<CritIdx>,
    /// Advancements completed by this event, whose rewards are now due.
    pub completed: Vec<AdvIdx>,
    /// Criteria the event might have completed but orewyn could not tell: a part
    /// of their condition is unsupported or a fact is not known.
    pub undecided: Vec<CritIdx>,
}

impl Progress {
    /// Checks the event against the criteria still listening for its trigger.
    pub fn handle(
        &mut self,
        catalogue: &Catalogue,
        event: &TriggerEvent,
        at: Timestamp,
        external: &dyn External,
    ) -> Outcome {
        let mut outcome = Outcome::default();
        if self.listening(event.trigger) == 0 {
            return outcome;
        }
        let path = event.trigger.spec().subject;
        let subject = match event.facts.at(path) {
            Some(Fact::Id(id)) if !path.is_empty() => Some(id),
            _ => None,
        };
        for i in catalogue.candidates(event.trigger, subject).iter() {
            if !self.active.get(i.index()) {
                continue;
            }
            let Some(c) = catalogue.criterion(i) else {
                continue;
            };
            match c.conditions.test(&event.facts, event, external) {
                Verdict::True => {
                    let was = self.is_done(c.advancement);
                    self.grant(catalogue, i, at);
                    outcome.granted.push(i);
                    if !was && self.is_done(c.advancement) {
                        outcome.completed.push(c.advancement);
                    }
                }
                Verdict::Unknown => outcome.undecided.push(i),
                Verdict::False => {}
            }
        }
        outcome
    }
}
