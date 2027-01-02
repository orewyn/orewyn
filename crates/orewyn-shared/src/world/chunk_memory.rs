//! The bytes of a chunk that another version of it does not share: what an old version alone
//! keeps in memory ([ADR-3243](../../../../docs/adr/ADR-3243-a-chunk-clone-shares-its-parts.md)).

use crate::world::BlockPos;
use crate::world::chunk::{BlockEntity, Chunk};
use crate::world::light::{ChunkLight, SectionLight};
use crate::world::prelude::*;
use crate::world::section::ChunkSection;
use crate::world::shared::Shared;
use crate::world::ticks::SavedTick;
use crate::world::{SavedBoat, SavedCart, SavedEntity, SavedFall, SavedPlaced};

/// The two counters in front of every shared allocation.
pub(crate) const COUNTERS: usize = 2 * size_of::<usize>();

impl Chunk {
    /// The bytes that this chunk holds and `newer`, a later version of it, does not share.
    /// With no `newer`, every byte of the chunk. The chunk itself is counted in full, so a
    /// caller asks only about a chunk that is not `newer`.
    // ponytail: what an entity holds on the heap is not counted, only its own size; ask each
    // saved entity for its bytes if plugins keep views of crowded chunks.
    #[must_use]
    pub fn bytes_apart(&self, newer: Option<&Self>) -> usize {
        size_of::<Self>() + COUNTERS + self.containers_apart(newer) + self.rest_apart(newer)
    }

    /// The containers of the sections, the heightmaps and the light.
    fn containers_apart(&self, newer: Option<&Self>) -> usize {
        let sections = (self.sections.iter().enumerate()).map(|(at, section)| {
            let newer = newer.and_then(|n| n.sections.get(at));
            section.blocks.bytes_apart(newer.map(|n| &n.blocks))
                + section.biomes.bytes_apart(newer.map(|n| &n.biomes))
        });
        self.sections.capacity() * size_of::<ChunkSection>()
            + sections.sum::<usize>()
            + self.heightmaps.bytes_apart(newer.map(|n| &n.heightmaps))
            + light_apart(&self.light, newer.map(|n| &n.light))
    }

    /// Block entities, entities, stored values and what else a chunk carries.
    fn rest_apart(&self, newer: Option<&Self>) -> usize {
        let blocks = apart(
            &self.block_entities,
            newer.map(|n| &n.block_entities),
            |map| {
                let each = size_of::<(BlockPos, BlockEntity)>();
                map.values().map(|b| each + b.nbt.capacity()).sum()
            },
        );
        let data = apart(&self.data, newer.map(|n| &n.data), |map| {
            let each = size_of::<(Option<BlockPos>, Vec<u8>)>();
            map.values().map(|v| each + v.capacity()).sum()
        });
        let opaque = apart(&self.opaque, newer.map(|n| &n.opaque), Vec::capacity);
        let ticks = apart(&self.ticks, newer.map(|n| &n.ticks), |t| {
            let names = t.blocks.iter().chain(&t.fluids).map(|t| t.name.capacity());
            (t.blocks.capacity() + t.fluids.capacity()) * size_of::<SavedTick>()
                + names.sum::<usize>()
        });
        let placed = self.placed.as_ref().map_or(0, |placed| {
            let newer = newer.and_then(|n| n.placed.as_ref());
            apart(placed, newer, |v| v.capacity() * size_of::<SavedPlaced>())
        });
        let entities = self.entities.as_ref().map_or(0, |entities| {
            let newer = newer.and_then(|n| n.entities.as_ref());
            apart(entities, newer, |v| v.capacity() * size_of::<SavedEntity>())
        });
        blocks + data + opaque + ticks + placed + entities + self.own_lists()
    }

    /// The lists that every clone of a chunk copies.
    fn own_lists(&self) -> usize {
        self.falling.as_ref().map_or(0, Vec::capacity) * size_of::<SavedFall>()
            + self.minecarts.as_ref().map_or(0, Vec::capacity) * size_of::<SavedCart>()
            + self.boats.as_ref().map_or(0, Vec::capacity) * size_of::<SavedBoat>()
            + self.claims.len() * size_of::<(BlockPos, i32)>()
    }
}

/// The bytes of a shared part: none if `newer` shares it.
fn apart<T: Clone>(
    part: &Shared<T>,
    newer: Option<&Shared<T>>,
    heap: impl Fn(&T) -> usize,
) -> usize {
    if newer.is_some_and(|n| part.shares(n)) {
        return 0;
    }
    size_of::<T>() + COUNTERS + heap(part)
}

/// The two lists of light, and the arrays in them that `newer` does not share.
fn light_apart(light: &Shared<ChunkLight>, newer: Option<&Shared<ChunkLight>>) -> usize {
    apart(light, newer, |light| {
        let layer = |own: &[SectionLight], newer: Option<&Vec<SectionLight>>| {
            let arrays = own
                .iter()
                .enumerate()
                .map(|(at, section)| section.bytes_apart(newer.and_then(|n| n.get(at))));
            size_of_val(own) + arrays.sum::<usize>()
        };
        let newer = newer.map(|n| &**n);
        layer(&light.sky, newer.map(|n| &n.sky)) + layer(&light.block, newer.map(|n| &n.block))
    })
}
