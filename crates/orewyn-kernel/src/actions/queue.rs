//! Actions that wait for what plugins decide.

use orewyn_model::clock::{Clock as _, SystemClock};
use std::collections::BTreeMap;
use std::time::Instant;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Acted, ClientAction, Movement};

use super::{Actions, Queued};

impl Actions {
    /// Queues the action of the last sequence number for its event.
    fn push(&mut self, player: EntityId, action: ClientAction) {
        let (seq, arrival) = (self.seq, self.arrival);
        self.pending.push(Queued {
            player,
            seq,
            arrival,
            action,
        });
    }
}

/// When the window of `arrived` opened: `opens`, or the first receive before it. A kernel
/// that is late takes some actions after `opens` that it got before, and counted from there
/// they would all arrive at 0.
fn window(opens: Instant, arrived: &[(u64, Acted)]) -> Instant {
    let received = arrived.iter().filter_map(|(_, a)| a.received);
    received.fold(opens, Instant::min)
}

/// The arrival of each action that came from a client, counted from `since`.
fn stamp(actions: &mut [(u64, Acted)], since: Instant) {
    for (_, a) in actions {
        if let Some(received) = a.received {
            let after = received.saturating_duration_since(since).as_micros();
            a.arrival = u32::try_from(after).unwrap_or(u32::MAX);
        }
    }
}

impl State {
    /// The actions that the edge queued, each with its arrival: microseconds after the
    /// window of the tick opened, which is when the kernel stopped taking actions for the
    /// tick before, or the first receive of those still waiting, if that was earlier. A replayed action has no receive time and keeps what was recorded
    /// ([ADR-0486](../../../../docs/adr/ADR-0486-client-events-carry-their-arrival.md)).
    /// Each comes with the number of player events queued before it.
    pub(crate) fn arrivals(&mut self) -> Vec<(u64, Acted)> {
        let opens = self.actions.opens.take();
        let opens = opens.unwrap_or_else(|| SystemClock.now());
        // What an intake left for this tick, then what arrived since.
        let mut actions = std::mem::take(&mut self.intake.later);
        let mut arrived = self.events.drain_some_actions(usize::MAX);
        let since = window(opens, &arrived);
        self.actions.drained = Some(since);
        stamp(&mut arrived, since);
        actions.append(&mut arrived);
        actions
    }

    /// Up to `max` queued actions, taken between the steps of a tick or between ticks.
    pub(crate) fn arrivals_now(&mut self, max: usize) -> Vec<(u64, Acted)> {
        let mut actions = self.events.drain_some_actions(max);
        let since = self.actions.drained.unwrap_or_else(|| SystemClock.now());
        stamp(&mut actions, since);
        actions
    }

    /// Notes the arrival of an action for the events that it raises.
    pub(super) fn taken(&mut self, a: &Acted) {
        self.actions.arrival = Some(a.arrival);
    }

    /// Ends the actions of a tick: the moves that nobody watches apply.
    pub(super) fn all_taken(&mut self, last: BTreeMap<EntityId, Movement>) {
        self.actions.arrival = None;
        for (player, m) in last {
            self.apply_movement(player, &m);
        }
    }

    /// Queues an action that a plugin watches, to be decided in this tick.
    pub(crate) fn queue_watched(&mut self, player: EntityId, action: ClientAction) {
        self.actions.seq += 1;
        self.queued_hand(player, self.actions.seq, &action);
        if matches!(action, ClientAction::Attack { .. }) {
            self.queued_attack(player, self.actions.seq);
        }
        self.actions.push(player, action);
    }

    /// Queues an event that the kernel itself raises for a container screen, if a plugin
    /// watches it. It is decided in the next tick, or in this one for an action of a client
    /// that raised no event.
    pub(crate) fn raise_screen(&mut self, player: EntityId, action: ClientAction) -> bool {
        if !action.event().is_some_and(|event| self.watched(event)) {
            return false;
        }
        self.actions.seq += 1;
        self.actions.push(player, action);
        true
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn actions_that_waited_for_a_late_kernel_keep_their_distance() {
        let first = SystemClock.now();
        let swing = |after| Acted {
            uuid: uuid::Uuid::nil(),
            action: ClientAction::Swing,
            arrival: 0,
            received: Some(first + Duration::from_millis(after)),
        };
        let mut late = [(0, swing(0)), (0, swing(5))];
        let since = window(first + Duration::from_millis(40), &late);
        stamp(&mut late, since);
        assert_eq!([late[0].1.arrival, late[1].1.arrival], [0, 5_000]);
    }
}
