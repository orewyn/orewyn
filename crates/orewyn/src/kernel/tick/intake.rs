//! What arrives between two ticks, or between two steps of one, is applied then and not at
//! the next tick: client actions and player events, in the order the edge queued them
//! ([ADR-0683](../../../../../docs/adr/ADR-0683-player-events-apply-when-they-arrive.md)).

use std::collections::VecDeque;

use crate::kernel::events::chain::New;
use crate::kernel::tick::State;
use crate::model::{EdgeEvent, Input};

mod order;

pub(crate) use order::{Intake, Step};
use order::{Takes, close_run, of_player, of_player_input};

/// The most actions of one batch. A flood waits for the next point, so it cannot delay a
/// tick by more than one batch.
const BATCH: usize = 256;

/// The most events that the intake holds for the tick. Past it the rest stay in their
/// bounded queue, which refuses more, and nothing is taken in until the tick.
const HELD: usize = 1024;

/// The inputs that a recording says were taken at a point.
pub(crate) type Taken = (u32, Vec<Input>);

impl State {
    /// Takes in what waits, applies it and tells clients what it changed. Costs two reads
    /// of a counter when nothing waits.
    pub(crate) fn intake(&mut self) {
        let steps = self.batch();
        if steps.is_empty() {
            return;
        }
        let from = self.noted();
        let mut acted = false;
        for step in steps {
            // What the actions raised is heard while their player is still there.
            if acted && matches!(&step, Step::Event(e) if matches!(**e, EdgeEvent::Left { .. })) {
                self.post_raised();
            }
            acted |= matches!(step, Step::Acts(_));
            self.apply_step(step);
        }
        self.taken_at(from, self.intake.point);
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

    /// Everything that waits, for the start of a tick.
    pub(crate) fn tick_steps(&mut self) -> Vec<Step> {
        self.pull_events(usize::MAX);
        let acts = self.arrivals();
        let players = self.intake.waiting.iter().filter(|(_, e)| of_player(e));
        let takes = Takes {
            replies: true,
            players: players.count().saturating_sub(self.intake.reserved()),
        };
        let mut steps = self.intake.merge(acts, false, takes);
        let figures = self.connection_figures();
        if !figures.is_empty() {
            steps.push(Step::Acts(figures));
        }
        steps
    }

    pub(crate) fn apply_step(&mut self, step: Step) {
        match step {
            Step::Event(event) => self.take_event(*event),
            Step::Acts(acts) => {
                for a in &acts {
                    self.note(|| Input::Acted(a.clone()));
                }
                self.apply_acts(acts);
            }
        }
    }

    /// Moves what the presence queue holds into the intake. Always before the actions are
    /// drained, so that an action queued before an event is drained with it.
    fn pull_events(&mut self, max: usize) {
        for event in self.events.drain_some_presence(max) {
            self.intake.pulled += 1;
            self.intake.waiting.push_back((self.intake.pulled, event));
        }
    }

    fn batch(&mut self) -> Vec<Step> {
        if self.intake.script.is_some() {
            return self.scripted();
        }
        if !self.can_take_now() {
            return Vec::new();
        }
        self.pull_events(HELD.saturating_sub(self.intake.waiting.len()));
        let mut acts = std::mem::take(&mut self.intake.later);
        let arrived = self.arrivals_now(BATCH);
        let more = arrived.len() == BATCH;
        acts.extend(arrived);
        self.intake.merge(acts, more, Takes::BETWEEN)
    }

    /// What the recording took at this point. Its player events are taken from the queue,
    /// where the replay has put them.
    fn scripted(&mut self) -> Vec<Step> {
        let point = self.intake.point;
        let script = self.intake.script.as_mut();
        let here = script.and_then(|s| s.front().is_some_and(|b| b.0 == point).then_some(s));
        let Some((_, inputs)) = here.and_then(VecDeque::pop_front) else {
            return Vec::new();
        };
        self.pull_events(usize::MAX);
        let (mut steps, mut run, mut takes) = (Vec::new(), Vec::new(), Takes::BETWEEN);
        for input in inputs {
            if of_player_input(&input) {
                close_run(&mut run, &mut steps);
                steps.extend(self.intake.next_event(u64::MAX, &mut takes));
            } else if let Input::Acted(acted) = input {
                run.push(acted);
            }
        }
        close_run(&mut run, &mut steps);
        steps
    }

    /// Whether something waits that need not wait for the next tick.
    pub(crate) fn can_take_now(&self) -> bool {
        self.intake.waiting.len() < HELD
            && (self.events.has_actions() || self.events.has_presence())
    }

    /// Posts to plugins what has been raised since the last post, and applies what they ask
    /// for in answer.
    pub(crate) fn post_raised(&mut self) {
        let raised = self.raised_events();
        self.post(raised);
    }

    /// Posts `raised` to plugins and applies what they ask for in answer.
    pub(crate) fn post(&mut self, raised: Vec<New>) {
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
