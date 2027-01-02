//! The order of what an intake applies: player events come before the actions that were
//! queued after them.

use std::collections::VecDeque;

use super::Taken;
use crate::model::ChunkJobs;
use crate::model::{Acted, EdgeEvent, Input};

/// What the kernel keeps for its intakes.
#[derive(Debug, Default)]
pub(crate) struct Intake {
    /// The point of the tick that runs: 0 between ticks, then one for each place between
    /// two steps.
    pub(crate) point: u32,
    /// What a replay takes, and where. `None` outside a replay.
    pub(crate) script: Option<VecDeque<Taken>>,
    /// Actions that came after a player event that is still in its queue.
    pub(crate) later: Vec<(u64, Acted)>,
    /// What was pulled from the presence queue and is not applied yet, each with its
    /// place in the queue.
    pub(super) waiting: VecDeque<(u64, EdgeEvent)>,
    /// How many events were ever pulled.
    pub(super) pulled: u64,
    /// The chunk steps are taken in with the next batch.
    pub(crate) chunks_due: bool,
    /// The answers of calls on players who are away, from the thread that has their data.
    pub(crate) away: crate::kernel::nbt_data::AwayAnswers,
}

/// One thing to apply.
pub(crate) enum Step {
    /// An event of the presence queue.
    Event(Box<EdgeEvent>),
    /// Actions with no player event between them.
    Acts(Vec<Acted>),
    /// A round of chunk steps between two ticks; a replay says which world did what.
    Chunks(Option<(String, Box<ChunkJobs>)>),
}

/// Which waiting events may be applied now.
pub(super) struct Takes {
    /// Whether what only a tick takes in may be: replies to plugins and the like.
    pub(super) replies: bool,
    /// How many player events may be. A replay keeps the rest for later points.
    pub(super) players: usize,
}

impl Takes {
    pub(super) const BETWEEN: Self = Self {
        replies: false,
        players: usize::MAX,
    };
}

/// Whether an intake takes the event in: a join, a leave, a client change or a console
/// line. The rest wait for the tick. A console completion is one of the rest: it is not
/// recorded, so it must not move what a tick does.
pub(super) fn of_player(event: &EdgeEvent) -> bool {
    matches!(
        event,
        EdgeEvent::Joined { .. }
            | EdgeEvent::Left { .. }
            | EdgeEvent::LoginAbandoned { .. }
            | EdgeEvent::Client { .. }
            | EdgeEvent::Console { .. }
    )
}

/// The same for a recorded input.
pub(super) fn of_player_input(input: &Input) -> bool {
    matches!(
        input,
        Input::Joined { .. }
            | Input::Left { .. }
            | Input::LoginAbandoned { .. }
            | Input::Client { .. }
            | Input::Console(_)
            | Input::Rcon(_)
    )
}

pub(super) fn close_run(run: &mut Vec<Acted>, steps: &mut Vec<Step>) {
    if !run.is_empty() {
        steps.push(Step::Acts(std::mem::take(run)));
    }
}

impl Intake {
    /// The next event that may be applied, if it was queued at or before place `upto`.
    pub(super) fn next_event(&mut self, upto: u64, takes: &mut Takes) -> Option<Step> {
        let at = self.waiting.iter().position(|(_, event)| {
            if of_player(event) {
                takes.players > 0
            } else {
                takes.replies
            }
        })?;
        if self.waiting.get(at)?.0 > upto {
            return None;
        }
        let (_, event) = self.waiting.remove(at)?;
        if of_player(&event) {
            takes.players -= 1;
        }
        Some(Step::Event(Box::new(event)))
    }

    /// Puts actions and events in the order they were queued. With `more` actions still
    /// queued, the events after the last one here wait for them.
    pub(super) fn merge(
        &mut self,
        acts: Vec<(u64, Acted)>,
        more: bool,
        mut takes: Takes,
    ) -> Vec<Step> {
        let (mut steps, mut run) = (Vec::new(), Vec::new());
        let mut acts = acts.into_iter();
        for (after, act) in acts.by_ref() {
            if after > self.pulled {
                self.later.push((after, act));
                break;
            }
            while let Some(event) = self.next_event(after, &mut takes) {
                close_run(&mut run, &mut steps);
                steps.push(event);
            }
            run.push(act);
        }
        self.later.extend(acts);
        close_run(&mut run, &mut steps);
        if !more {
            steps.extend(std::iter::from_fn(|| self.next_event(u64::MAX, &mut takes)));
        }
        steps
    }

    /// The player events that a replay takes at later points of this tick.
    pub(super) fn reserved(&self) -> usize {
        let script = self.script.iter().flatten();
        let inputs = script.flat_map(|(_, inputs)| inputs);
        inputs.filter(|i| of_player_input(i)).count()
    }
}
