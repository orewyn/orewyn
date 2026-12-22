//! What a decoration changed in one chunk, so that it can be written again into a fresh copy of
//! the chunk without running the decoration.

use super::ChunkData;
use crate::worldgen::features::registry::State;

/// The blocks that differ and the post processing marks that were added.
///
/// Whatever else decoration comes to write into [`ChunkData`] belongs here too, or a served
/// chunk loses it.
#[derive(Default)]
pub struct ChunkChanges {
    /// Index into the states of the chunk, and the new state.
    states: Vec<(u32, State)>,
    post_process: Vec<[i32; 3]>,
}

/// How many states are compared at once: one layer of a chunk.
const LAYER: usize = 256;

impl ChunkData {
    /// What turns `before` into this chunk. `before` is an earlier state of the same chunk.
    #[must_use]
    pub fn changes_since(&self, before: &Self) -> ChunkChanges {
        let mut states = Vec::new();
        let layers = self.states.chunks(LAYER).zip(before.states.chunks(LAYER));
        for (layer, (now, then)) in (0_u32..).zip(layers) {
            if now == then {
                continue;
            }
            for (i, (new, old)) in (layer * LAYER as u32..).zip(now.iter().zip(then)) {
                if new != old {
                    states.push((i, *new));
                }
            }
        }
        let marks = self.post_process.get(before.post_process.len()..);
        ChunkChanges {
            states,
            post_process: marks.unwrap_or_default().to_vec(),
        }
    }

    /// Writes `changes` into the chunk. The heightmaps that follow writes must not be taken
    /// yet: they are read from the blocks on first use.
    pub(crate) fn apply(&mut self, changes: &ChunkChanges) {
        for (i, state) in &changes.states {
            if let Some(slot) = self.states.get_mut(*i as usize) {
                *slot = *state;
            }
        }
        self.post_process.extend_from_slice(&changes.post_process);
    }
}
