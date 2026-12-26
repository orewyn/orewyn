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
    /// the recording, and in a replay finds it full where the recording did.
    pub(crate) fn send_noted(&mut self, entity: EntityId, command: PlayerCommand) -> bool {
        if self.tap.is_none() || !self.clients.contains_key(&entity) {
            return self.send_unrecorded(entity, command);
        }
        let sends = self.sends.entry(entity).or_default();
        let nth = sends.made;
        sends.made += 1;
        let sent = if sends.refused.contains(&nth) {
            self.owe_dropped(entity, &command);
            false
        } else {
            self.send_unrecorded(entity, command)
        };
        if !sent {
            self.sends.entry(entity).or_default().full.push(nth);
        }
        sent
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
