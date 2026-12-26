//! The entities that structures place, the only ones that generation writes
//! ([ADR-0264](../../../../../../../../docs/adr/ADR-0264-one-list-of-structure-entities.md)).

use orewyn_shared::world::{Compound, Tag};

use super::{ChunkData, Region};

/// An entity that a structure placed.
#[derive(Debug, Clone, PartialEq)]
pub enum StructureEntity {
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

/// The data of an entity of the type `id` at `at`.
fn data(id: &str, at: [f64; 3], fields: impl IntoIterator<Item = (&'static str, Tag)>) -> Compound {
    let pos = Tag::List(at.into_iter().map(Tag::Double).collect());
    let own = [("id", Tag::String(id.into())), ("Pos", pos)];
    let all = own.into_iter().chain(fields);
    all.map(|(key, value)| (key.to_owned(), value)).collect()
}

impl StructureEntity {
    /// The block that it is in and its saved data, under vanilla's keys and without a UUID.
    pub(crate) fn saved(&self) -> ([i32; 3], Compound) {
        let block = self.block();
        let [x, y, z] = block.map(f64::from);
        let saved = match *self {
            Self::EndCrystal { yaw, .. } => data(
                "minecraft:end_crystal",
                [x + 0.5, y, z + 0.5],
                [(
                    "Rotation",
                    Tag::List(vec![Tag::Float(yaw), Tag::Float(0.0)]),
                )],
            ),
            Self::ArmorStand { ref nbt, .. } | Self::Mob { ref nbt, .. } => nbt.clone(),
        };
        (block, saved)
    }

    /// The block that it is in.
    const fn block(&self) -> [i32; 3] {
        match self {
            Self::ArmorStand { block, .. }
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
