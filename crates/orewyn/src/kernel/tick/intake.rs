//! What arrives between two ticks, or between two steps of one, is applied then and not at
//! the next tick ([ADR-0582](../../../../../docs/adr/ADR-0582-actions-apply-when-they-arrive.md)).

use std::collections::VecDeque;

use crate::kernel::events::chain::New;
use crate::kernel::tick::State;
use crate::model::{Acted, Input};

/// The most actions of one batch. A flood waits for the next point, so it cannot delay a
/// tick by more than one batch.
const BATCH: usize = 256;

/// One batch of actions that a recording says was taken at a point.
pub(crate) type Taken = (u32, Vec<Acted>);

/// What the kernel keeps for its intakes.
#[derive(Debug, Default)]
pub(crate) struct Intake {
    /// The point of the tick that runs: 0 between ticks, then one for each place between
    /// two steps.
    pub(crate) point: u32,
    /// What a replay takes, and where. `None` outside a replay.
    pub(crate) script: Option<VecDeque<Taken>>,
    /// Actions of players whose join the next tick takes in.
    pub(crate) later: Vec<Acted>,
}

impl State {
    /// Takes in the actions that wait, applies them and tells clients what they changed.
    /// Costs one read of a counter when nothing waits.
    pub(crate) fn intake(&mut self) {
        let acts = self.batch();
        if acts.is_empty() {
            return;
        }
        let point = self.intake.point;
        self.note(|| Input::Taken {
            point,
            acts: acts.clone(),
        });
        self.apply_acts(acts);
        self.post_raised();
        if self.blocks.waits_to_flush() {
            self.flush_blocks();
        }
        // Entities are published at the end of a tick, so who waits is told then.
        self.worlds.publish_view();
    }

    /// The next point between two steps of the tick.
    pub(crate) fn next_point(&mut self) {
        self.intake.point += 1;
        self.intake();
    }

    fn batch(&mut self) -> Vec<Acted> {
        if let Some(script) = &mut self.intake.script {
            let here = script.front().is_some_and(|(p, _)| *p == self.intake.point);
            let batch = here.then(|| script.pop_front()).flatten();
            return batch.map(|(_, acts)| acts).unwrap_or_default();
        }
        // What waits for the next tick goes first: an action must not overtake it.
        if !self.can_take_now() {
            return Vec::new();
        }
        let acts = self.arrivals_now(BATCH);
        // Read after the drain: an event sent before one of these actions is counted by now.
        let early =
            self.events.has_presence() || acts.iter().any(|a| !self.players.contains_key(&a.uuid));
        if early {
            self.intake.later.extend(acts);
            return Vec::new();
        }
        acts
    }

    /// Whether actions wait that need not wait for the next tick.
    pub(crate) fn can_take_now(&self) -> bool {
        self.events.has_actions() && !self.events.has_presence() && self.intake.later.is_empty()
    }

    /// Posts to plugins what has been raised since the last post, and applies what they ask
    /// for in answer.
    pub(crate) fn post_raised(&mut self) {
        let raised: Vec<New> = self.raised_events();
        if raised.is_empty() {
            return;
        }
        self.publish_stances();
        self.publish_inventories();
        let left = self.run_chain(raised);
        self.deferred.extend(left);
        self.apply_ops();
    }
}
