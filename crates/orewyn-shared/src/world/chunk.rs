//! A chunk: sections, heightmaps, light, block entities, status and the opaque part.

use crate::world::Shared;
use crate::world::prelude::*;
use alloc::collections::BTreeMap;

use crate::world::dimension::Dimension;
use crate::world::heightmap::Heightmaps;
use crate::world::light::{ChunkLight, LIGHT_BYTES, SectionLight};
use crate::world::palette::Strategy;
use crate::world::pos::{BlockPos, ChunkPos};
use crate::world::section::ChunkSection;
use crate::world::status::Status;
use crate::world::ticks::ChunkTicks;
use crate::world::{SavedBoat, SavedCart, SavedEntity, SavedFall, SavedPlaced};

/// A block entity as data: a position and an NBT compound. Nothing runs it in 0.1.0.
///
/// The NBT is binary, big-endian, with an unnamed root compound, as the network sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockEntity {
    /// Where it is.
    pub pos: BlockPos,
    /// The NBT compound, with the position keys left out.
    pub nbt: Vec<u8>,
}

/// How a chunk stores its containers: the strategies for blocks and biomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Formats {
    /// The strategy for block states.
    pub blocks: Strategy,
    /// The strategy for biomes.
    pub biomes: Strategy,
}

/// A column of chunk sections. A clone shares the parts of its original until one of the two
/// changes a part ([ADR-3243](../../../../docs/adr/ADR-3243-a-chunk-clone-shares-its-parts.md)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    /// Where the chunk is.
    pub pos: ChunkPos,
    /// How tall the dimension is.
    pub dimension: Dimension,
    /// How far the chunk has come.
    pub status: Status,
    /// The chunk sections, lowest first.
    pub sections: Vec<ChunkSection>,
    /// The heightmaps.
    pub heightmaps: Heightmaps,
    /// Sky and block light.
    pub light: Shared<ChunkLight>,
    /// Block entities, in position order.
    pub block_entities: Shared<BTreeMap<BlockPos, BlockEntity>>,
    /// Scheduled ticks. While a chunk is loaded in a running world, the kernel's queue holds
    /// them, and writes them here when it saves the chunk.
    pub ticks: Shared<ChunkTicks>,
    /// The falling blocks among its entities. `None` leaves the entities as `opaque` holds them. A
    /// running world states the list, empty when the last one has landed.
    pub falling: Option<Vec<SavedFall>>,
    /// The minecarts among its entities, as `falling` holds the falling blocks.
    pub minecarts: Option<Vec<SavedCart>>,
    /// The boats among its entities, as `minecarts` holds the carts.
    pub boats: Option<Vec<SavedBoat>>,
    /// The armour stands, item frames and paintings among its entities. `None` for a chunk
    /// that has had none.
    pub placed: Option<Shared<Vec<SavedPlaced>>>,
    /// The other entities that the kernel runs or keeps: mobs, loose items and orbs, and what
    /// plugins spawned. `None` for a chunk that has had none.
    pub entities: Option<Shared<Vec<SavedEntity>>>,
    /// The tickets taken at the points of interest of its blocks. A point with no entry has
    /// all its tickets free ([`crate::world::poi::points_in`]).
    pub claims: BTreeMap<BlockPos, i32>,
    /// What plugins store on the chunk (key `None`) and on its blocks: one binary NBT
    /// compound each, saved with the chunk. A block loses its own when it becomes another.
    pub data: Shared<BTreeMap<Option<BlockPos>, Vec<u8>>>,
    /// Data that Orewyn does not understand (unknown NBT keys, upgrade data),
    /// as an NBT compound that storage writes back unchanged. Empty for none.
    pub opaque: Shared<Vec<u8>>,
    /// How the containers are stored.
    pub formats: Formats,
}

impl Chunk {
    /// About how many bytes the chunk holds: two for each block and biome cell of its
    /// sections, and its light. For limits, not for accounting.
    #[must_use]
    pub fn approx_bytes(&self) -> usize {
        let data = |l: &&SectionLight| matches!(l, SectionLight::Data(_));
        let light = self.light.sky.iter().chain(&self.light.block);
        self.sections.len() * 8192 + light.filter(data).count() * LIGHT_BYTES
    }

    /// A chunk at status `empty`: every block `air`, every biome `biome`, not lit.
    #[must_use]
    pub fn empty(
        pos: ChunkPos,
        dimension: Dimension,
        formats: Formats,
        air: u32,
        biome: u32,
    ) -> Self {
        let n = dimension.sections();
        Self {
            pos,
            dimension,
            status: Status::Empty,
            sections: (0..n)
                .map(|_| ChunkSection::filled(formats.blocks, air, formats.biomes, biome))
                .collect(),
            heightmaps: Heightmaps::default(),
            light: ChunkLight::unlit(n).into(),
            block_entities: Shared::default(),
            ticks: Shared::default(),
            falling: None,
            minecarts: None,
            boats: None,
            placed: None,
            entities: None,
            claims: BTreeMap::new(),
            data: Shared::default(),
            opaque: Shared::default(),
            formats,
        }
    }

    /// Packs the containers of every chunk section ([`PalettedContainer::pack`]). The kernel calls
    /// it on what a generator returns. It changes no block and no biome.
    ///
    /// [`PalettedContainer::pack`]: crate::world::PalettedContainer::pack
    pub fn pack(&mut self) {
        self.sections.iter_mut().for_each(ChunkSection::pack);
    }

    fn locate(&self, x: i32, y: i32, z: i32) -> Option<(usize, usize, usize, usize)> {
        if x >> 4 != self.pos.x || z >> 4 != self.pos.z {
            return None;
        }
        let rel = y.checked_sub(self.dimension.min_y)?;
        if !(0..self.dimension.height).contains(&rel) {
            return None;
        }
        let s = usize::try_from(rel >> 4).ok()?;
        let low = |v: i32| usize::try_from(v & 15).ok();
        Some((s, low(x)?, low(rel)?, low(z)?))
    }

    /// The chunk section that holds the world height `y`, or `None` outside the chunk.
    #[must_use]
    pub fn section_at(&self, y: i32) -> Option<&ChunkSection> {
        let rel = y.checked_sub(self.dimension.min_y)?;
        if !(0..self.dimension.height).contains(&rel) {
            return None;
        }
        self.sections.get(usize::try_from(rel >> 4).ok()?)
    }

    /// The block state at a world position, or `None` outside the chunk.
    #[must_use]
    #[inline]
    pub fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        let (s, bx, by, bz) = self.locate(x, y, z)?;
        Some(self.sections.get(s)?.block(bx, by, bz))
    }

    /// Sets a block state at a world position and returns the old one. Returns `None` outside the
    /// chunk.
    pub fn set_block(&mut self, x: i32, y: i32, z: i32, state: u32) -> Option<u32> {
        let (s, bx, by, bz) = self.locate(x, y, z)?;
        Some(self.sections.get_mut(s)?.set_block(bx, by, bz, state))
    }

    /// The positions of the blocks whose state `wanted` accepts, lowest first. A chunk section
    /// whose palette has none costs no look at its blocks.
    pub fn find_blocks(&self, wanted: impl Fn(u32) -> bool + Copy) -> Vec<BlockPos> {
        let mut out = Vec::new();
        let base = [self.pos.x.saturating_mul(16), self.pos.z.saturating_mul(16)];
        for (bottom, section) in (self.dimension.min_y..).step_by(16).zip(&self.sections) {
            if section.blocks.count(wanted) == 0 {
                continue;
            }
            for (y, z, x) in (0..16).flat_map(|y| (0..256).map(move |i| (y, i / 16, i % 16))) {
                let at = |v: i32| usize::try_from(v).unwrap_or(0);
                if wanted(section.block(at(x), at(y), at(z))) {
                    out.push(BlockPos::new(base[0] + x, bottom + y, base[1] + z));
                }
            }
        }
        out
    }

    /// The biome at a world position, or `None` outside the chunk.
    #[must_use]
    pub fn biome(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        let (s, bx, by, bz) = self.locate(x, y, z)?;
        Some(self.sections.get(s)?.biome(bx, by, bz))
    }

    /// Sets the biome at a world position and returns the old one. Returns `None` outside the
    /// chunk.
    pub fn set_biome(&mut self, x: i32, y: i32, z: i32, biome: u32) -> Option<u32> {
        let (s, bx, by, bz) = self.locate(x, y, z)?;
        Some(self.sections.get_mut(s)?.set_biome(bx, by, bz, biome))
    }

    /// The sky or block light at a world position, or `None` outside the chunk or when unlit.
    #[must_use]
    pub fn light_at(&self, sky: bool, x: i32, y: i32, z: i32) -> Option<u8> {
        let (s, bx, by, bz) = self.locate(x, y, z)?;
        let layer = if sky {
            &self.light.sky
        } else {
            &self.light.block
        };
        layer.get(s + 1)?.get(bx, by, bz)
    }
}
