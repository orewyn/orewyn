//! The end of a tick: what changed goes to the clients, then the acknowledgements.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::model::{ChunkChange, PlayerCommand};
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use super::block_changes::BlockChanges;
use super::write::Changed;
use crate::kernel::chunks::Relit;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What changed in one chunk.
#[derive(Default)]
pub(super) struct Delta {
    pub blocks: Vec<(Pos, u32)>,
    entities: Vec<Pos>,
    sky_light: u64,
    block_light: u64,
    biomes: bool,
}

pub(super) type ByChunk = BTreeMap<ChunkPos, Delta>;

pub(super) fn by_chunk(changed: BlockChanges, entities: BTreeSet<Pos>, relit: &[Relit]) -> ByChunk {
    let mut out = ByChunk::new();
    for (chunk, blocks) in changed.into_chunks() {
        out.entry(chunk).or_default().blocks = blocks;
    }
    for pos in entities {
        out.entry(ChunkPos::of_block(pos[0], pos[2]))
            .or_default()
            .entities
            .push(pos);
    }
    for r in relit {
        let delta = out.entry(r.pos).or_default();
        (delta.sky_light, delta.block_light) = (r.sky, r.block);
    }
    out
}

impl super::Blocks {
    /// Whether changes or acknowledgements wait to be sent.
    pub(crate) fn waits_to_flush(&self) -> bool {
        !self.changed.is_empty() || !self.acks.is_empty()
    }
}

impl State {
    /// Lights the changed places again, publishes the changed chunks to readers, sends them to
    /// the clients that have them and acknowledges the block changes of the tick.
    pub(crate) fn flush_blocks(&mut self) {
        self.flush(true);
    }

    /// [`Self::flush_blocks`] for what was taken in between ticks and between their steps. No
    /// chunk is lit as a whole here: a tick has a fixed number of those, and lighting more
    /// between two ticks started the next one late (orewyn/orewyn#3310).
    pub(crate) fn flush_taken(&mut self) {
        self.flush(false);
    }

    fn flush(&mut self, whole: bool) {
        self.drop_broken();
        let mut all = std::mem::take(&mut self.blocks.changed);
        let mut all_entities = std::mem::take(&mut self.blocks.entities);
        let worlds: Vec<String> = self.chunks.keys().cloned().collect();
        for world in worlds {
            let Some(chunks) = self.chunks.get_mut(&world) else {
                continue;
            };
            let mut relit = chunks.relight(&self.pool, whole);
            let Changed {
                blocks: changed,
                before_events,
                events,
                cues,
                biomes,
                ..
            } = all.remove(&world).unwrap_or_default();
            if !events.is_empty() {
                let relit = std::mem::take(&mut relit);
                let early = by_chunk(before_events, BTreeSet::new(), &relit);
                self.send_changes(&world, early);
                self.play(&world, events);
            }
            let entities = all_entities.remove(&world).unwrap_or_default();
            let mut late = by_chunk(changed, entities, &relit);
            for pos in biomes {
                late.entry(pos).or_default().biomes = true;
            }
            self.send_changes(&world, late);
            self.play(&world, cues);
        }
        for (world, pos) in std::mem::take(&mut self.blocks.stored) {
            let chunk = self.chunks.get(&world).and_then(|c| c.full(pos));
            self.worlds.publish_chunks(&world, chunk, &[]);
        }
        self.publish_ticks(false);
        self.send_sign_editors();
        let acks = std::mem::take(&mut self.blocks.acks);
        for (player, mut sequence) in acks {
            if let Some(waiting) = self.blocks.asked.first_waiting(player)
                && waiting <= sequence
            {
                self.blocks.acks.insert(player, sequence);
                sequence = waiting - 1;
                if sequence <= 0 {
                    continue;
                }
            }
            self.send_command(player, PlayerCommand::BlockAck(sequence));
        }
    }

    /// Publishes the changed chunks of a world and sends them to the clients that have them.
    fn send_changes(&mut self, world: &str, deltas: ByChunk) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        if deltas.is_empty() {
            return;
        }
        // Shared, so that the edge builds its packets once for every viewer.
        let messages: Vec<(ChunkPos, Arc<ChunkChange>)> = deltas
            .into_iter()
            .filter_map(|(pos, delta)| {
                let chunk = chunks.full(pos)?;
                let change = ChunkChange {
                    chunk,
                    blocks: delta.blocks,
                    entities: delta.entities,
                    sky_light: delta.sky_light,
                    block_light: delta.block_light,
                    biomes: delta.biomes,
                };
                Some((pos, Arc::new(change)))
            })
            .collect();
        let now = messages.iter().map(|(_, c)| Arc::clone(&c.chunk));
        self.worlds.publish_chunks(world, now, &[]);
        for (pos, change) in messages {
            self.tell_viewers(world, pos, &change);
        }
    }

    fn tell_viewers(&mut self, world: &str, pos: ChunkPos, change: &Arc<ChunkChange>) {
        let viewers: Vec<EntityId> = self
            .streams
            .iter()
            .filter(|(_, s)| s.sees(world, pos))
            .map(|(e, _)| *e)
            .collect();
        for viewer in viewers {
            let command = PlayerCommand::ChunkChanged(Arc::clone(change));
            if !self.send_command(viewer, command)
                && let Some(stream) = self.streams.get_mut(&viewer)
            {
                stream.resend(pos);
            }
        }
    }
}
