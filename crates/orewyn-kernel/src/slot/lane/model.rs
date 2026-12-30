//! Every order in which the tick and a thread of the plugins can use the inbox of a lane
//! ([ADR-3259](../../../../../docs/adr/ADR-3259-a-model-checker-walks-the-concurrent-state-machines.md)).
//! The tick posts the calls of a phase, then takes the answers in order, and gives a call up
//! at any moment of its wait. The thread takes a letter, runs it and ends it.

use std::collections::BTreeSet;

use stateright::{Checker as _, Model, Property};

use super::inbox::Inbox;

/// Calls of each phase of the tick.
const PHASES: [u8; 3] = [2, 1, 2];

#[derive(Clone, Debug, Hash, PartialEq, Eq, Default)]
struct State {
    inbox: Inbox<()>,
    /// Threads that were asked to take the letters and have not stopped.
    drains: u8,
    /// The letters that the threads run now.
    running: Vec<u64>,
    /// The letters that started, in that order.
    started: Vec<u64>,
    ended: BTreeSet<u64>,
    phase: usize,
    /// Calls that are not posted yet in this phase.
    to_post: u8,
    /// Calls whose answers the tick has not taken.
    waits: Vec<u64>,
    given_up: BTreeSet<u64>,
    /// Given up before they started.
    taken_out: BTreeSet<u64>,
    /// The letter that ran when the tick last gave a call up.
    in_the_way: Option<u64>,
    /// Calls in step that were late at once.
    late: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    TickPosts,
    TickTakesTheAnswer,
    TickGivesUp,
    ThreadTakes,
    ThreadEndsTheLetter,
}

struct Scheduler;

fn post(s: &mut State) {
    s.to_post -= 1;
    if s.inbox.stalled() {
        s.late += 1;
        return;
    }
    let (id, start) = s.inbox.post(());
    s.drains += u8::from(start);
    s.waits.push(id);
}

fn give_up(s: &mut State) {
    let id = s.waits.remove(0);
    s.inbox.give_up(id);
    s.given_up.insert(id);
    s.in_the_way = s.running.first().copied();
    if !s.started.contains(&id) {
        s.taken_out.insert(id);
    }
}

fn take(s: &mut State) {
    match s.inbox.take() {
        Some((id, ())) => {
            s.running.push(id);
            s.started.push(id);
        }
        None => s.drains -= 1,
    }
}

impl Model for Scheduler {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        vec![State {
            to_post: PHASES[0],
            ..State::default()
        }]
    }

    fn actions(&self, s: &State, actions: &mut Vec<Action>) {
        if s.to_post > 0 {
            actions.push(Action::TickPosts);
        } else if let Some(id) = s.waits.first() {
            if s.ended.contains(id) {
                actions.push(Action::TickTakesTheAnswer);
            }
            actions.push(Action::TickGivesUp);
        }
        // A thread that runs a letter takes the next one only after it.
        if usize::from(s.drains) > s.running.len() {
            actions.push(Action::ThreadTakes);
        }
        if !s.running.is_empty() {
            actions.push(Action::ThreadEndsTheLetter);
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = last.clone();
        match action {
            Action::TickPosts => post(&mut s),
            Action::TickTakesTheAnswer => drop(s.waits.remove(0)),
            Action::TickGivesUp => give_up(&mut s),
            Action::ThreadTakes => take(&mut s),
            Action::ThreadEndsTheLetter => {
                let id = s.running.remove(0);
                s.inbox.finished(id);
                s.ended.insert(id);
            }
        }
        if s.to_post == 0 && s.waits.is_empty() && s.phase + 1 < PHASES.len() {
            s.phase += 1;
            s.to_post = PHASES[s.phase];
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always("the calls of a lane run one at a time", |_, s: &State| {
                s.running.len() <= 1 && s.drains <= 1
            }),
            Property::always("calls run in the order of their posts", |_, s: &State| {
                s.started.is_sorted()
            }),
            Property::always("a call that was taken out never runs", |_, s: &State| {
                s.started.iter().all(|id| !s.taken_out.contains(id))
            }),
            Property::always("a letter that waits has a thread", |_, s: &State| {
                let gone = |id: &u64| s.started.contains(id) || s.given_up.contains(id);
                s.drains > 0 || s.waits.iter().all(gone)
            }),
            Property::always(
                "the lane stalls until the handler in the way has ended",
                |_, s: &State| {
                    s.inbox.stalled() == s.in_the_way.is_some_and(|id| !s.ended.contains(&id))
                },
            ),
            Property::sometimes("a call is taken out", |_, s: &State| {
                !s.taken_out.is_empty()
            }),
            Property::sometimes("a call is late at once", |_, s: &State| s.late > 0),
            Property::sometimes("a given-up handler ends", |_, s: &State| {
                s.given_up.iter().any(|id| s.ended.contains(id))
            }),
        ]
    }
}

#[test]
fn model_of_the_plugin_scheduler() {
    Scheduler.checker().spawn_bfs().join().assert_properties();
}
