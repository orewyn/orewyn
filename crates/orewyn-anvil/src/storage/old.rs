//! Reading the chunks of an older version, which new terrain blends with.

use orewyn_shared::world::provider::OldChunk;
use orewyn_shared::world::{ChunkPos, Dimension, Status};

use super::{Open, lock};
use crate::dimensions::SaveWorlds;
use crate::error::AnvilError;
use crate::upgrade::{Source, Upgrade};
use crate::wire::{Nbt, NbtCompound};

impl Open {
    /// What a load needs of the world.
    pub(super) fn source<'a>(
        &'a self,
        upgrade: Option<&'a Upgrade>,
        worlds: SaveWorlds,
    ) -> Source<'a> {
        Source {
            worlds,
            codec: &self.codec,
            // A read-only world is not upgraded: an older chunk is an error.
            upgrade: upgrade.filter(|_| self.lock.is_some()),
            folder: &self.folder,
            regions: &self.regions,
            sidecars: &self.sidecars,
            seed: self.seed,
        }
    }

    /// The chunk at `pos` if it holds `blending_data` once it is upgraded, as every chunk
    /// that an older version generated does, and has terrain, with or without features.
    pub(super) fn old_chunk(
        &self,
        upgrade: Option<&Upgrade>,
        worlds: SaveWorlds,
        pos: ChunkPos,
    ) -> Result<Option<OldChunk>, AnvilError> {
        let source = self.source(upgrade, worlds);
        let Some(data) = source.blending_data(pos)? else {
            return Ok(None);
        };
        let Some(chunk) = source.load(pos)? else {
            return Ok(None);
        };
        if chunk.status < Status::Carvers {
            return Ok(None);
        }
        let (min_section, max_section) = sections(&data, chunk.dimension)?;
        // Generation replaces what storage does not model of a half-made chunk, so the
        // save puts the blending data back.
        if chunk.status < Status::Features {
            lock(&self.blending).keep_data(pos, data.clone());
        }
        Ok(Some(OldChunk {
            chunk,
            min_section,
            max_section,
            heights: heights(&data),
        }))
    }
}

/// The sections of the old terrain, which must lie in the dimension: a file can say anything.
fn sections(data: &NbtCompound, extent: Dimension) -> Result<(i32, i32), AnvilError> {
    let (min, max) = (int(data, "min_section")?, int(data, "max_section")?);
    let (lowest, top) = (extent.min_y >> 4, (extent.min_y + extent.height) >> 4);
    if lowest <= min && min < max && max <= top {
        Ok((min, max))
    } else {
        Err(AnvilError::Invalid(format!(
            "blending_data: sections {min} to {max} are outside the world"
        )))
    }
}

fn int(data: &NbtCompound, key: &str) -> Result<i32, AnvilError> {
    match data.get(key) {
        Some(Nbt::Int(v)) => Ok(*v),
        _ => Err(AnvilError::Invalid(format!("blending_data: no {key}"))),
    }
}

fn heights(data: &NbtCompound) -> Option<Vec<f32>> {
    let Some(Nbt::List(list)) = data.get("heights") else {
        return None;
    };
    list.items()
        .iter()
        .map(|item| match item {
            #[expect(clippy::cast_possible_truncation, reason = "vanilla reads floats")]
            Nbt::Double(v) => Some(*v as f32),
            Nbt::Float(v) => Some(*v),
            _ => None,
        })
        .collect()
}
