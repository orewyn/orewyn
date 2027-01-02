//! Light: 2048 bytes for each chunk section, and one extra section below and above.

use alloc::sync::Arc;

use crate::world::chunk_memory::COUNTERS;
use crate::world::error::WorldError;
use crate::world::pos::ChunkPos;
use crate::world::prelude::*;
use crate::world::section::block_index;

/// Bytes of the light of one chunk section: 4096 nibbles.
pub const LIGHT_BYTES: usize = 2048;

/// The light of one chunk section in one layer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SectionLight {
    /// Not calculated yet. This is not the same as all zero.
    #[default]
    Unlit,
    /// Every block has this level (0 to 15).
    Uniform(u8),
    /// One nibble for each block, `y * 256 + z * 16 + x`, low nibble first.
    Data(Arc<[u8; LIGHT_BYTES]>),
}

impl SectionLight {
    /// The bytes of the array, unless `newer` shares it.
    pub(crate) fn bytes_apart(&self, newer: Option<&Self>) -> usize {
        match (self, newer) {
            (Self::Data(own), Some(Self::Data(new))) if Arc::ptr_eq(own, new) => 0,
            (Self::Data(_), _) => LIGHT_BYTES + COUNTERS,
            _ => 0,
        }
    }

    /// The level at a block of the chunk section (each of `x`, `y`, `z` 0 to 15). `None` if unlit.
    #[must_use]
    pub fn get(&self, x: usize, y: usize, z: usize) -> Option<u8> {
        match self {
            Self::Unlit => None,
            Self::Uniform(l) => Some(*l),
            Self::Data(data) => {
                let n = block_index(x, y, z);
                let byte = data.get(n >> 1).copied().unwrap_or(0);
                Some(if n & 1 == 0 { byte & 15 } else { byte >> 4 })
            }
        }
    }

    /// Sets the level at a block. An unlit or uniform section becomes data first.
    pub fn set(&mut self, x: usize, y: usize, z: usize, level: u8) {
        if let Self::Uniform(l) = self {
            if *l == level & 15 {
                return;
            }
            let b = (*l & 15) | ((*l & 15) << 4);
            *self = Self::Data(Arc::new([b; LIGHT_BYTES]));
        } else if matches!(self, Self::Unlit) {
            *self = Self::Data(Arc::new([0; LIGHT_BYTES]));
        }
        if let Self::Data(data) = self {
            let data = Arc::make_mut(data);
            let n = block_index(x, y, z);
            if let Some(byte) = data.get_mut(n >> 1) {
                let level = level & 15;
                *byte = if n & 1 == 0 {
                    (*byte & 0xf0) | level
                } else {
                    (*byte & 0x0f) | (level << 4)
                };
            }
        }
    }
}

/// The light of a chunk. It has sky and block layers, each with one entry for every chunk section
/// plus one below and one above the build height (`sections + 2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChunkLight {
    /// Sky light, lowest first.
    pub sky: Vec<SectionLight>,
    /// Block light, lowest first.
    pub block: Vec<SectionLight>,
}

impl ChunkLight {
    /// Light that is not calculated yet, for a chunk with `sections` chunk sections.
    #[must_use]
    pub fn unlit(sections: usize) -> Self {
        Self {
            sky: vec![SectionLight::Unlit; sections + 2],
            block: vec![SectionLight::Unlit; sections + 2],
        }
    }

    /// Whether both layers are fully calculated.
    #[must_use]
    pub fn is_lit(&self) -> bool {
        let lit = |l: &Vec<SectionLight>| l.iter().all(|s| !matches!(s, SectionLight::Unlit));
        lit(&self.sky) && lit(&self.block)
    }

    /// Checks the layer lengths for a chunk with `sections` chunk sections.
    ///
    /// # Errors
    ///
    /// Fails if a layer has the wrong length.
    pub fn check(&self, sections: usize) -> Result<(), WorldError> {
        if self.sky.len() == sections + 2 && self.block.len() == sections + 2 {
            Ok(())
        } else {
            Err(WorldError::Invalid(format!(
                "light has {} and {} entries for {sections} chunk sections",
                self.sky.len(),
                self.block.len()
            )))
        }
    }
}

/// A light section that block changes made different.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LightSection {
    /// The chunk that it belongs to.
    pub chunk: ChunkPos,
    /// Sky light, not block light.
    pub sky: bool,
    /// Its place in the layer of [`ChunkLight`]: 0 is below the dimension.
    pub index: usize,
    /// The new light.
    pub light: SectionLight,
}
