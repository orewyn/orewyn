//! Which commands did not fit in a player's queue. When that happens depends on how fast the
//! client reads, so a recording keeps it and a replay takes it from there
//! ([ADR-0633](../../../../../docs/adr/ADR-0633-a-recording-keeps-the-sends-that-found-a-queue-full.md)).

use std::collections::BTreeSet;

use crate::kernel::replay::TickRecord;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::PlayerCommand;

/// The sends to one player in one tick, counted from 0.
#[derive(Default)]
pub(crate) struct Sends {
    made: u32,
    /// The sends that found the queue full.
    full: Vec<u32>,
    /// The sends that found it full in the recording that this run replays.
    refused: BTreeSet<u32>,
}

impl State {
    /// [`Self::send_unrecorded`] for a command that a replay sends too: notes a full queue in
    /// the recording, and in a replay finds it full where the recording did. Whether the
    /// client gets the command.
    pub(crate) fn send_noted(&mut self, entity: EntityId, command: PlayerCommand) -> bool {
        if !self.clients.contains_key(&entity) {
            return false;
        }
        // Nothing overtakes what is kept for a client that is behind.
        let refused = if self.play.behind.contains_key(&entity) {
            Some(command)
        } else {
            self.offer_noted(entity, command)
        };
        refused.is_none_or(|command| self.hold_back(entity, command))
    }

    /// Queues a command and notes for the recording if it did not fit, when it comes back.
    pub(crate) fn offer_noted(
        &mut self,
        entity: EntityId,
        command: PlayerCommand,
    ) -> Option<PlayerCommand> {
        if self.tap.is_none() {
            return self.offer(entity, command);
        }
        let sends = self.sends.entry(entity).or_default();
        let nth = sends.made;
        sends.made += 1;
        let refused = if sends.refused.contains(&nth) {
            Some(command)
        } else {
            self.offer(entity, command)
        };
        if refused.is_some() {
            self.sends.entry(entity).or_default().full.push(nth);
        }
        refused
    }

    /// Takes from `record` which sends of the next tick find a queue full.
    pub(crate) fn follow_sends(&mut self, record: &TickRecord) {
        for &(entity, nth) in &record.full_queues {
            let sends = self.sends.entry(EntityId(entity)).or_default();
            sends.refused.insert(nth);
        }
    }

    /// The sends of the tick that found a queue full, by player, and starts the next count.
    pub(super) fn take_full_queues(&mut self) -> Vec<(u64, u32)> {
        std::mem::take(&mut self.sends)
            .into_iter()
            .flat_map(|(entity, sends)| sends.full.into_iter().map(move |nth| (entity.0, nth)))
            .collect()
    }
}
