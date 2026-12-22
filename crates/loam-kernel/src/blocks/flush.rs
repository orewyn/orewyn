//! The end of a tick: what changed goes to the clients, then the acknowledgements.

use loam_model::{ChunkChange, PlayerCommand};
use loam_world::ChunkPos;
use loam_world::behaviour::Pos;

use super::write::Changed;
use crate::store::EntityId;
use crate::tick::State;

/// The changes of one chunk.
type ByChunk = std::collections::BTreeMap<ChunkPos, Vec<(Pos, u32)>>;

fn by_chunk(changed: Changed) -> ByChunk {
    let mut out = ByChunk::new();
    for (pos, state) in changed {
        out.entry(ChunkPos::of_block(pos[0], pos[2]))
            .or_default()
            .push((pos, state));
    }
    out
}

impl State {
    /// Publishes the changed chunks to readers, sends them to the clients that have them and
    /// acknowledges the block changes of the tick.
    pub(crate) fn flush_blocks(&mut self) {
        for (world, changed) in std::mem::take(&mut self.blocks.changed) {
            if changed.is_empty() {
                continue;
            }
            let Some(chunks) = self.chunks.get(&world) else {
                continue;
            };
            self.worlds.publish_chunks(&world, chunks.full_chunks());
            let changes: Vec<(ChunkPos, ChunkChange)> = by_chunk(changed)
                .into_iter()
                .filter_map(|(pos, blocks)| {
                    let change = ChunkChange {
                        chunk: chunks.full(pos)?,
                        blocks,
                        sky_light: 0,
                        block_light: 0,
                    };
                    Some((pos, change))
                })
                .collect();
            for (pos, change) in changes {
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
