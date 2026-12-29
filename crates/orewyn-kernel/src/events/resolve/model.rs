//! Every order in which the decisions of six plugins can reach the merge, and every retry
//! after an apply check that fails
//! ([ADR-3259](../../../../../docs/adr/ADR-3259-a-model-checker-walks-the-concurrent-state-machines.md)).
//! A plugin that has not answered when the merge runs has no decision in it. The merge and
//! the retry are those of the kernel.

mod world;

use std::collections::BTreeMap;

use stateright::{Checker as _, Model, Property};

use super::{Resolution, drop_winners, resolve};
use crate::kernel::events::decision::Outcome;
use world::{CHECK, PLUGINS, decided, defaults, event};

#[derive(Clone, Debug, Hash, PartialEq, Eq, Default)]
struct State {
    /// The plugins in the order in which their decisions came.
    order: Vec<usize>,
    /// Apply checks that failed.
    failed: usize,
    refused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Answers(usize),
    CheckFails,
}

/// The merge after the state's failed checks, what they dropped, and whether the event is
/// refused.
fn merged(order: &[usize], failed: usize) -> (Resolution, BTreeMap<usize, String>, bool) {
    let (def, decided, defaults) = (event(), decided(order), defaults());
    let mut dropped = BTreeMap::new();
    let mut resolution = resolve(&def, &decided, &dropped, &defaults);
    for _ in 0..failed {
        let left = drop_winners(&def, CHECK, &decided, &resolution, &mut dropped);
        if left.is_some() {
            resolution = resolve(&def, &decided, &dropped, &defaults);
        }
        if left != Some(true) {
            return (resolution, dropped, true);
        }
    }
    (resolution, dropped, false)
}

fn result(order: &[usize], failed: usize) -> Resolution {
    let mut resolution = merged(order, failed).0;
    // Only the indices of the winners, and the records of what was dropped, follow the
    // order in which the decisions came.
    resolution.winners.clear();
    resolution
        .records
        .retain(|r| !matches!(r.outcome, Outcome::Dropped(_)));
    resolution
}

struct Merge;

impl Model for Merge {
    type State = State;
    type Action = Action;

    fn init_states(&self) -> Vec<State> {
        vec![State::default()]
    }

    fn actions(&self, s: &State, actions: &mut Vec<Action>) {
        if s.failed == 0 {
            let silent = (0..PLUGINS).filter(|p| !s.order.contains(p));
            actions.extend(silent.map(Action::Answers));
        }
        if !s.refused {
            actions.push(Action::CheckFails);
        }
    }

    fn next_state(&self, last: &State, action: Action) -> Option<State> {
        let mut s = last.clone();
        match action {
            Action::Answers(p) => s.order.push(p),
            Action::CheckFails => {
                s.failed += 1;
                s.refused = merged(&s.order, s.failed).2;
            }
        }
        Some(s)
    }

    fn properties(&self) -> Vec<Property<Self>> {
        vec![
            Property::always(
                "the order of the answers changes nothing",
                |_, s: &State| {
                    let mut sorted = s.order.clone();
                    sorted.sort_unstable();
                    result(&s.order, s.failed) == result(&sorted, s.failed)
                },
            ),
            Property::always("the rules of the bands and kinds hold", |_, s: &State| {
                world::rules_hold(&s.order, &merged(&s.order, s.failed).0)
            }),
            Property::always("a dropped decision stays out", |_, s: &State| {
                let (resolution, dropped, _) = merged(&s.order, s.failed);
                let out = |r: &&super::Record| matches!(r.outcome, Outcome::Dropped(_));
                resolution.records.iter().filter(out).count() == dropped.len()
                    && resolution
                        .winners
                        .values()
                        .flatten()
                        .all(|i| !dropped.contains_key(i))
            }),
            Property::always("each retry drops a decision or ends", |_, s: &State| {
                s.refused || merged(&s.order, s.failed).1.len() >= s.failed
            }),
            Property::sometimes("a retry goes on with a lower decision", |_, s: &State| {
                s.failed > 0 && !s.refused
            }),
            Property::sometimes("the retries end in a refusal", |_, s: &State| s.refused),
        ]
    }
}

#[test]
fn model_of_the_merge_of_decisions() {
    Merge.checker().spawn_bfs().join().assert_properties();
}
