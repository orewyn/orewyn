//! The entities that structures place, the only ones that generation writes
//! ([ADR i0193](../../../../../../../../docs/adr/i0193-one-list-of-structure-entities.md)).

use super::{ChunkData, Region};
use crate::vanilla::worldgen::math::java;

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
    /// A mob that a structure template holds.
    Mob(TemplateMob),
}

/// A mob of a template, where it stands in the world.
#[derive(Debug, Clone, PartialEq)]
pub struct TemplateMob {
    /// Its entity type, with the namespace.
    pub kind: std::sync::Arc<str>,
    /// The position of its feet.
    pub position: [f64; 3],
    /// The direction it faces, in degrees.
    pub yaw: f32,
}

impl StructureEntity {
    /// The block that it is in.
    fn block(&self) -> [i32; 3] {
        match self {
            Self::ChestCart { at, .. } => *at,
            Self::ItemFrame { block, .. } => *block,
            Self::Mob(mob) => mob.position.map(|c| java::d2i(c.floor())),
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
