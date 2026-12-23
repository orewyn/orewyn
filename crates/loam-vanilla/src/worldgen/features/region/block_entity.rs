//! The block entities of the chunks: what generation writes into them.

use loam_world::{Compound, Tag};

use super::{ChunkData, Region};

/// The keys of a saved block entity that name it and place it, which a template cannot change.
const FIXED: [&str; 4] = ["id", "x", "y", "z"];

impl ChunkData {
    /// The block entities of the chunk, by block coordinates, without position keys.
    pub fn block_entities(&self) -> impl Iterator<Item = ([i32; 3], &Compound)> {
        self.block_entities.iter().map(|(pos, data)| (*pos, data))
    }

    /// What `setBlock` does to the block entity at `pos`: a block with one gets a new one, and
    /// any other block removes what was there.
    pub(super) fn replace_block_entity(&mut self, pos: [i32; 3], new: Option<&Compound>) {
        match new {
            Some(data) => {
                self.block_entities.insert(pos, data.clone());
            }
            None if !self.block_entities.is_empty() => {
                self.block_entities.remove(&pos);
            }
            None => {}
        }
    }
}

impl Region {
    /// The data of the block entity at a position.
    #[must_use]
    pub fn block_entity(&self, x: i32, y: i32, z: i32) -> Option<&Compound> {
        self.chunk((x >> 4, z >> 4))?.block_entities.get(&[x, y, z])
    }

    /// `getBlockEntity`, to fill it. [`Self::set`] makes the block entity, so set the block
    /// first.
    pub fn block_entity_mut(&mut self, x: i32, y: i32, z: i32) -> Option<&mut Compound> {
        self.chunk_mut((x >> 4, z >> 4))?
            .block_entities
            .get_mut(&[x, y, z])
    }

    /// `loadWithComponents`: lays the keys of `data`, such as the NBT of a template block, over
    /// the block entity at a position. False when the block there has none.
    pub fn load_block_entity(&mut self, x: i32, y: i32, z: i32, data: &Compound) -> bool {
        let Some(entity) = self.block_entity_mut(x, y, z) else {
            return false;
        };
        for (key, value) in data {
            if !FIXED.contains(&key.as_str()) {
                entity.insert(key.clone(), value.clone());
            }
        }
        true
    }

    /// `RandomizableContainer.setBlockEntityLootTable`: the loot table that fills the
    /// container when it is first opened, with its seed.
    pub fn set_loot(&mut self, [x, y, z]: [i32; 3], table: &str, seed: i64) {
        if let Some(entity) = self.block_entity_mut(x, y, z) {
            // A container with a loot table saves no items.
            entity.remove("Items");
            entity.insert("LootTable".into(), Tag::String(table.into()));
            entity.insert("LootTableSeed".into(), Tag::Long(seed));
        }
    }

    /// `BaseSpawner.setEntityId`: what the spawner at a position spawns.
    pub fn set_spawner_mob(&mut self, [x, y, z]: [i32; 3], mob: &str) {
        if let Some(entity) = self.block_entity_mut(x, y, z) {
            let id = Compound::from([("id".into(), Tag::String(mob.into()))]);
            let data = Compound::from([("entity".into(), Tag::Compound(id))]);
            entity.insert("SpawnData".into(), Tag::Compound(data));
        }
    }
}
