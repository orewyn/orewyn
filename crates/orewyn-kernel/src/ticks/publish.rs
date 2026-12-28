//! Publishes the ticks that wait, for `host:blocks/read.ticks`.

use std::collections::BTreeMap;

use orewyn_shared::world::ChunkPos;

use super::queue::TickQueue;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::tick::State;
use crate::kernel::worlds::blocks::{PublishedTick, Waiting};

impl State {
    /// Publishes the chunks whose ticks changed, once a plugin reads ticks. In a tick this
    /// keeps them in step with the chunks that are published. Only the end of a tick moves
    /// the tick that delays count from, and adds worlds.
    pub(crate) fn publish_ticks(&mut self, end_of_tick: bool) {
        let wanted = self.worlds.wants_ticks();
        let mut changed: BTreeMap<String, Vec<ChunkPos>> = BTreeMap::new();
        for (world, chunks) in &mut self.chunks {
            let mut of = chunks.ticks.blocks.take_changed();
            of.extend(chunks.ticks.fluids.take_changed());
            if wanted && !of.is_empty() {
                changed.insert(world.clone(), of.into_iter().collect());
            }
        }
        if !wanted || (!end_of_tick && changed.is_empty()) {
            return;
        }
        let all = &self.chunks;
        self.worlds.publish_waiting(|held| {
            held.retain(|world, _| all.contains_key(world));
            for (world, chunks) in all {
                let mut of = changed.remove(world).unwrap_or_default();
                if end_of_tick && !held.contains_key(world) {
                    // The first time: every open chunk.
                    of = chunks.ticks.blocks.open_chunks().collect();
                    held.insert(world.clone(), Waiting::default());
                }
                if let Some(waiting) = held.get_mut(world) {
                    if end_of_tick {
                        waiting.now = chunks.now();
                    }
                    chunks.update_waiting(waiting, &of);
                }
            }
        });
    }
}

impl WorldChunks {
    fn update_waiting(&self, waiting: &mut Waiting, changed: &[ChunkPos]) {
        for &pos in changed {
            let mut ticks = Vec::new();
            add(&mut ticks, &self.ticks.blocks, pos, false);
            add(&mut ticks, &self.ticks.fluids, pos, true);
            if ticks.is_empty() {
                waiting.chunks.remove(&pos);
            } else {
                waiting.chunks.insert(pos, ticks.into());
            }
        }
    }
}

fn add(out: &mut Vec<PublishedTick>, queue: &TickQueue, chunk: ChunkPos, fluid: bool) {
    let waiting = queue.waiting(chunk);
    out.extend(waiting.map(|(pos, due, priority, order)| PublishedTick {
        pos,
        due,
        priority,
        order,
        fluid,
    }));
}
