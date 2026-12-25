//! The entities that structures place, the only ones that generation writes
//! ([ADR i0193](../../../../../../../../docs/adr/i0193-one-list-of-structure-entities.md)).

use orewyn_shared::world::Compound;

use super::{ChunkData, Region};

/// An entity that a structure placed.
#[derive(Debug, Clone, PartialEq)]
pub enum StructureEntity {
    /// A chest minecart, with the loot table that fills it when it is first opened.
    ChestCart {
        /// The block of its rail.
        at: [i32; 3],
        /// The name of its loot table.
        loot_table: &'static str,
        /// The seed of its loot.
        seed: i64,
    },
    /// An item frame with one item in it.
    ItemFrame {
        /// The block it occupies.
        block: [i32; 3],
        /// The side it faces, 0 (down) to 5 (east).
        facing: u8,
        /// The name of the item in it.
        item: &'static str,
    },
    /// An armour stand of a structure template.
    ArmorStand {
        /// The block it stands in.
        block: [i32; 3],
        /// Its saved data, with its position and rotation in the world and no UUID.
        nbt: Compound,
    },
    /// The end crystal on an obsidian column of the End.
    EndCrystal {
        /// The block it stands in.
        block: [i32; 3],
        /// Which way it is turned.
        yaw: f32,
    },
    /// A mob of a structure template.
    Mob {
        /// The block it stands in.
        block: [i32; 3],
        /// Its saved data, with its position and rotation in the world.
        nbt: Compound,
    },
}

impl StructureEntity {
    /// The block that it is in.
    const fn block(&self) -> [i32; 3] {
        match self {
            Self::ChestCart { at, .. } => *at,
            Self::ItemFrame { block, .. }
            | Self::ArmorStand { block, .. }
            | Self::EndCrystal { block, .. }
            | Self::Mob { block, .. } => *block,
        }
    }
}

impl ChunkData {
    /// The entities of the structures of the chunk.
    #[must_use]
    pub fn entities(&self) -> &[StructureEntity] {
        &self.entities
    }
}

impl Region {
    /// Adds an entity to the chunk that holds its block. Nothing outside the region.
    pub fn add_entity(&mut self, entity: StructureEntity) {
        let [x, _, z] = entity.block();
        if let Some(chunk) = self.chunk_mut((x >> 4, z >> 4)) {
            chunk.entities.push(entity);
        }
    }
}
