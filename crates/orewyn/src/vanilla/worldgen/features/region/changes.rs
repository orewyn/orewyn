//! What a decoration changed in one chunk, so that it can be written again into a fresh copy of
//! the chunk without running the decoration.

use crate::vanilla::worldgen::math::java;
use orewyn_shared::world::Compound;

use super::{ChestCart, ChunkData};
use crate::vanilla::worldgen::features::registry::State;

/// The blocks, block entities and notes that differ, and the post processing marks and chest
/// minecarts that were added.
///
/// Whatever else decoration comes to write into [`ChunkData`] belongs here too, or a served
/// chunk loses it.
#[derive(Default)]
pub struct ChunkChanges {
    /// Index into the states of the chunk, and the new state.
    states: Vec<(u32, State)>,
    post_process: Vec<[i32; 3]>,
    /// `None` where the block entity was removed.
    block_entities: Vec<([i32; 3], Option<Compound>)>,
    notes: Vec<([i32; 3], [i32; 2])>,
    chest_carts: Vec<ChestCart>,
}

impl ChunkChanges {
    /// The positions that the decoration marked for the update of their shape.
    #[must_use]
    pub fn marks(&self) -> &[[i32; 3]] {
        &self.post_process
    }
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
            for (i, (new, old)) in
                (layer * java::count(LAYER).cast_unsigned()..).zip(now.iter().zip(then))
            {
                if new != old {
                    states.push((i, *new));
                }
            }
        }
        let marks = self.post_process.get(before.post_process.len()..);
        let now = &self.block_entities;
        let written = now
            .iter()
            .filter(|(pos, data)| before.block_entities.get(*pos) != Some(*data))
            .map(|(pos, data)| (*pos, Some(data.clone())));
        let removed = before
            .block_entities
            .keys()
            .filter(|pos| !now.contains_key(*pos))
            .map(|pos| (*pos, None));
        let notes = self
            .notes
            .iter()
            .filter(|(key, value)| before.notes.get(*key) != Some(*value))
            .map(|(key, value)| (*key, *value))
            .collect();
        let carts = self.chest_carts.get(before.chest_carts.len()..);
        ChunkChanges {
            chest_carts: carts.unwrap_or_default().to_vec(),
            notes,
            block_entities: written.chain(removed).collect(),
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
        self.notes.extend(changes.notes.iter().copied());
        self.chest_carts.extend_from_slice(&changes.chest_carts);
        for (pos, data) in &changes.block_entities {
            self.replace_block_entity(*pos, data.as_ref());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use orewyn_shared::world::Tag;

    use super::{ChestCart, ChunkData};
    use crate::vanilla::worldgen::biome::ChunkBiomes;

    #[test]
    fn a_fresh_copy_gets_the_blocks_marks_and_block_entities_that_were_written() {
        let plains: Arc<str> = Arc::from("minecraft:plains");
        let biomes = ChunkBiomes::new((0, 0), (0, 16), 0, |_, _, _| Arc::clone(&plains));
        let mut before = ChunkData::new(vec![0; 4096], Arc::new(biomes));
        let data = |id: &str| [("id".to_owned(), Tag::String(id.into()))].into();
        before.replace_block_entity([1, 2, 3], Some(&data("kept")));
        before.replace_block_entity([4, 5, 6], Some(&data("removed")));
        let mut after = before.clone();
        after.states[300] = 7;
        after.post_process.push([1, 1, 1]);
        after.notes.insert([0, 64, 0], [71, 70]);
        after.replace_block_entity([4, 5, 6], None);
        after.replace_block_entity([7, 8, 9], Some(&data("new")));
        after.chest_carts.push(ChestCart {
            at: [1, 2, 3],
            loot_table: "minecraft:chests/abandoned_mineshaft",
            seed: 5,
        });
        let changes = after.changes_since(&before);
        before.apply(&changes);
        assert_eq!(before.states, after.states);
        assert_eq!(before.post_process, after.post_process);
        assert_eq!(before.block_entities, after.block_entities);
        assert_eq!(before.notes, after.notes);
        assert_eq!(before.chest_carts, after.chest_carts);
    }
}
