//! The end of a tick: what changed goes to the clients, then the acknowledgements.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_model::{ChunkChange, PlayerCommand};
use orewyn_world::ChunkPos;
use orewyn_world::behaviour::Pos;

use super::write::Changed;
use crate::chunks::Relit;
use crate::store::EntityId;
use crate::tick::State;

/// The changes of each chunk: blocks, then the masks of the light sections.
type ByChunk = BTreeMap<ChunkPos, (Vec<(Pos, u32)>, u64, u64)>;

fn by_chunk(changed: Changed, relit: &[Relit]) -> ByChunk {
    let mut out = ByChunk::new();
    for (pos, state) in changed {
        out.entry(ChunkPos::of_block(pos[0], pos[2]))
            .or_default()
            .0
            .push((pos, state));
    }
    for r in relit {
        let change = out.entry(r.pos).or_default();
        (change.1, change.2) = (r.sky, r.block);
    }
    out
}

impl State {
    /// Lights the changed places again, publishes the changed chunks to readers, sends them to
    /// the clients that have them and acknowledges the block changes of the tick.
    pub(crate) fn flush_blocks(&mut self) {
        let mut all = std::mem::take(&mut self.blocks.changed);
        let worlds: Vec<String> = self.chunks.keys().cloned().collect();
        for world in worlds {
            let Some(chunks) = self.chunks.get_mut(&world) else {
                continue;
            };
            let relit = chunks.relight(&self.pool);
            let changed = all.remove(&world).unwrap_or_default();
            if changed.is_empty() && relit.is_empty() {
                continue;
            }
            let messages: Vec<(ChunkPos, ChunkChange)> = by_chunk(changed, &relit)
                .into_iter()
                .filter_map(|(pos, (blocks, sky_light, block_light))| {
                    let chunk = chunks.full(pos)?;
                    let change = ChunkChange {
                        chunk,
                        blocks,
                        sky_light,
                        block_light,
                    };
                    Some((pos, change))
                })
                .collect();
            let now = messages.iter().map(|(_, c)| Arc::clone(&c.chunk));
            self.worlds.publish_chunks(&world, now, &[]);
            for (pos, change) in messages {
                self.tell_viewers(&world, pos, &change);
            }
        }
        for (player, sequence) in std::mem::take(&mut self.blocks.acks) {
            self.send_command(player, PlayerCommand::BlockAck(sequence));
        }
    }

    fn tell_viewers(&mut self, world: &str, pos: ChunkPos, change: &ChunkChange) {
        let viewers: Vec<EntityId> = self
            .streams
            .iter()
            .filter(|(_, s)| s.sees(world, pos))
            .map(|(e, _)| *e)
            .collect();
        for viewer in viewers {
            let command = PlayerCommand::ChunkChanged(Box::new(change.clone()));
            if !self.send_command(viewer, command)
                && let Some(stream) = self.streams.get_mut(&viewer)
            {
                stream.resend(pos);
            }
        }
    }
}
