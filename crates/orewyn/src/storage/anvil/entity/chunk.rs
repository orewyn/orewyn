//! The entities of one chunk, as `entities/r.<x>.<z>.mca` stores them
//! (vanilla's `EntityStorage`).

use crate::protocol::{Nbt, NbtCompound, NbtList};

use super::Entity;
use super::fields::{Field, Fields, put};
use crate::storage::anvil::compression::Compression;
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::world::Regions;

/// The entities of one chunk.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EntityChunk {
    /// The `DataVersion` of the game that wrote it.
    pub data_version: Option<i32>,
    /// The entities that are in this chunk and ride nothing.
    pub entities: Vec<Entity>,
    /// The other keys of the chunk, kept unchanged.
    pub extra: NbtCompound,
}

impl EntityChunk {
    /// Reads the chunk at `(x, z)`, or `None` if none is stored.
    ///
    /// # Errors
    ///
    /// Fails if the chunk is corrupt or has another `DataVersion` than `data_version`.
    pub fn load(
        regions: &mut Regions,
        x: i32,
        z: i32,
        data_version: i32,
    ) -> Result<Option<Self>, AnvilError> {
        let Some(nbt) = regions.read_nbt(x, z)? else {
            return Ok(None);
        };
        let chunk = Self::decode(&nbt, &format!("entity chunk ({x}, {z})"))?;
        // ponytail: other versions are refused. Upgrade path: the fixers of
        // `vanilla:upgrade` (milestone 0.1.4) for entity data from 1.18 on.
        match chunk.data_version {
            Some(found) if found != data_version => Err(AnvilError::DataVersion {
                x,
                z,
                found,
                expected: data_version,
            }),
            _ => Ok(Some(chunk)),
        }
    }

    /// Writes the chunk at `(x, z)`. A chunk with no entities is removed, as vanilla does.
    ///
    /// # Errors
    ///
    /// Fails if the region file cannot be written.
    pub fn save(
        &self,
        regions: &mut Regions,
        x: i32,
        z: i32,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        if self.entities.is_empty() && self.extra.iter().next().is_none() {
            return regions.delete_chunk(x, z);
        }
        let mut bytes = Vec::new();
        self.encode(x, z).encode_named("", &mut bytes);
        regions.write_chunk(x, z, &bytes, Compression::Zlib, timestamp)
    }

    /// Reads the NBT of an entity chunk. `what` names it in errors. The stored
    /// `Position` is not kept: [`EntityChunk::encode`] writes the chunk's own.
    ///
    /// # Errors
    ///
    /// Fails if `Entities` is not a list of compounds, so no entity is dropped unseen.
    pub fn decode(nbt: &NbtCompound, what: &str) -> Result<Self, AnvilError> {
        let mut fields = Fields::new(nbt);
        let data_version = fields.take("DataVersion");
        let _: Option<[i32; 2]> = fields.take("Position");
        let entities = match fields.take::<Nbt>("Entities") {
            None => Vec::new(),
            Some(Nbt::List(list)) => list
                .items()
                .iter()
                .map(Entity::from_nbt)
                .collect::<Option<_>>()
                .ok_or_else(|| AnvilError::corrupt(what, "an entity is not a compound"))?,
            Some(_) => return Err(AnvilError::corrupt(what, "`Entities` is not a list")),
        };
        Ok(Self {
            data_version,
            entities,
            extra: fields.rest(),
        })
    }

    /// The NBT of the chunk at `(x, z)`.
    #[must_use]
    pub fn encode(&self, x: i32, z: i32) -> NbtCompound {
        let mut out = self.extra.clone();
        put(&mut out, "DataVersion", self.data_version.as_ref());
        put(&mut out, "Position", Some(&[x, z]));
        let items = self.entities.iter().map(Entity::to_nbt).collect();
        // Every item is a compound, so the list cannot be mixed.
        out.insert(
            "Entities",
            Nbt::List(NbtList::new(items).unwrap_or_default()),
        );
        out
    }
}
