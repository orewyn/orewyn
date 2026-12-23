//! Reading and writing one block of the loaded chunks: the only place where the blocks of a
//! running world change.

use super::daylight::darkening;
use std::sync::Arc;

use orewyn_world::behaviour::{BlockView, Pos, Traits};
use orewyn_world::{BlockPos, Chunk, ChunkPos, HeightmapKind, Status};

use super::world::WorldChunks;

/// The heightmaps that the client reads, and what counts in each.
const MAPS: [HeightmapKind; 4] = [
    HeightmapKind::WorldSurface,
    HeightmapKind::OceanFloor,
    HeightmapKind::MotionBlocking,
    HeightmapKind::MotionBlockingNoLeaves,
];

impl BlockView for WorldChunks {
    fn state(&self, [x, y, z]: Pos) -> Option<u32> {
        let chunk = self
            .entries
            .get(&ChunkPos::of_block(x, z))?
            .chunk
            .as_ref()?;
        (chunk.status == Status::Full)
            .then(|| chunk.block(x, y, z))
            .flatten()
    }

    fn light(&self, [x, y, z]: Pos) -> Option<(u8, u8)> {
        let chunk = self.full(ChunkPos::of_block(x, z))?;
        let sky = chunk.light_at(true, x, y, z);
        let block = chunk.light_at(false, x, y, z);
        (sky.is_some() || block.is_some())
            .then(|| (sky.unwrap_or_default(), block.unwrap_or_default()))
    }

    fn sky_darken(&self) -> u8 {
        self.sky_darken
    }

    fn dimension_type(&self) -> &str {
        &self.settings.dimension_type
    }

    fn biome(&self, [x, y, z]: Pos) -> Option<u32> {
        self.full(ChunkPos::of_block(x, z))?.biome(x, y, z)
    }
}

/// Whether a block of a state counts for the heightmap.
fn counts(kind: HeightmapKind, air: bool, t: Option<Traits>) -> bool {
    let t = t.map_or((false, false, false), |t| {
        (t.blocks_motion, t.fluid, t.leaves)
    });
    let (motion, fluid, leaves) = t;
    match kind {
        HeightmapKind::OceanFloor => motion,
        HeightmapKind::MotionBlocking => motion || fluid,
        HeightmapKind::MotionBlockingNoLeaves => (motion || fluid) && !leaves,
        _ => !air,
    }
}

impl WorldChunks {
    /// Sets the time of day that light is read at.
    pub(crate) fn set_day_time(&mut self, day_time: u64) {
        // The Nether has no sky light to dim. ponytail: the End has some and no day; a world
        // does not know its dimension type here. Upgrade path: the timeline of the type.
        if self.settings.dimension.sky_light {
            self.sky_darken = darkening(day_time);
        }
    }

    /// Whether a block height is inside the world.
    pub(crate) fn inside_height(&self, y: i32) -> bool {
        let d = self.settings.dimension;
        let top = d.min_y.saturating_add(d.height);
        y > d.min_y && y < top
    }

    /// The state ID of air.
    pub(crate) fn air(&self) -> u32 {
        self.settings.air
    }

    /// The state ID of a water source.
    pub(crate) fn water(&self) -> Option<u32> {
        self.settings
            .blocks
            .as_ref()?
            .state_id("minecraft:water", &[])
    }

    /// Whether a state is water itself, not a block that holds water.
    pub(crate) fn is_water(&self, state: u32) -> bool {
        self.settings
            .blocks
            .as_ref()
            .is_some_and(|r| r.block_name(state) == Some("minecraft:water"))
    }

    /// The state without the water that it holds.
    pub(crate) fn dried(&self, state: u32) -> u32 {
        let dried = || {
            let registry = self.registry()?;
            let properties = &registry.state(state)?.properties;
            let properties: Vec<(&str, &str)> = properties
                .iter()
                .map(|(k, v)| {
                    let k: &str = k;
                    let dry = k == "waterlogged";
                    (k, if dry { "false" } else { v })
                })
                .collect();
            registry.state_id(registry.block_name(state)?, &properties)
        };
        dried().unwrap_or(state)
    }

    /// What the first provider that claims the block of a state knows about it.
    pub(crate) fn traits(&self, state: u32) -> Option<Traits> {
        self.behaviour(state).map(|b| b.traits(state))
    }

    /// The provider that answers for the block of a state.
    pub(crate) fn behaviour(
        &self,
        state: u32,
    ) -> Option<&Arc<dyn orewyn_world::behaviour::BlockBehaviour>> {
        let name = self.settings.blocks.as_ref()?.block_name(state)?;
        self.providers.blocks.iter().find(|b| b.claims(name))
    }

    /// Sets a block of a full chunk, keeps its heightmaps and drops a block entity whose block
    /// is gone. Returns the old state; `None` where the position is not in a full chunk.
    pub(crate) fn set_block(&mut self, [x, y, z]: Pos, state: u32) -> Option<u32> {
        let cp = ChunkPos::of_block(x, z);
        let old = self.state([x, y, z])?;
        if old == state {
            return Some(old);
        }
        let registry = self.settings.blocks.clone()?;
        let same_block = registry.block_name(old) == registry.block_name(state);
        let kinds: Vec<(HeightmapKind, bool)> = MAPS
            .iter()
            .map(|k| (*k, counts(*k, registry.is_air(state), self.traits(state))))
            .collect();
        let found: Vec<(HeightmapKind, Option<i32>)> = kinds
            .iter()
            .filter(|(_, matches)| !matches)
            .map(|(k, _)| (*k, self.top_below(*k, [x, y, z])))
            .collect();
        let entry = self.entries.get_mut(&cp)?;
        let chunk: &mut Chunk = Arc::make_mut(entry.chunk.as_mut()?);
        chunk.set_block(x, y, z, state)?;
        if !same_block {
            chunk.block_entities.remove(&BlockPos { x, y, z });
        }
        update_heights(chunk, [x, y, z], &kinds, &found);
        entry.version += 1;
        entry.written = true;
        self.mark_relight([x, y, z], old, state);
        Some(old)
    }

    /// The block states of the world.
    pub(crate) fn registry(&self) -> Option<&orewyn_world::BlockRegistry> {
        self.settings.blocks.as_deref()
    }

    /// [`Self::registry`], to keep while the chunks change.
    pub(crate) fn registry_arc(&self) -> Option<Arc<orewyn_world::BlockRegistry>> {
        self.settings.blocks.clone()
    }

    /// Whether a block of this height is one of the world.
    pub(crate) fn in_build_height(&self, y: i32) -> bool {
        let d = self.settings.dimension;
        y >= d.min_y && y < d.min_y.saturating_add(d.height)
    }

    /// The generator of this world, with what it is asked with.
    pub(crate) fn generator(
        &self,
    ) -> Option<(
        Arc<dyn orewyn_world::provider::WorldGenerator>,
        orewyn_world::provider::WorldCtx,
    )> {
        let generator = self.providers.generator.as_ref()?;
        Some((Arc::clone(generator), self.ctx.clone()))
    }

    /// The NBT of the block entity at a position of a full chunk.
    pub(crate) fn block_entity(&self, [x, y, z]: Pos) -> Option<&[u8]> {
        let chunk = self
            .entries
            .get(&ChunkPos::of_block(x, z))?
            .chunk
            .as_ref()?;
        let entity = chunk.block_entities.get(&BlockPos { x, y, z })?;
        Some(&entity.nbt)
    }

    /// Sets the NBT of a block entity, so the chunk is saved again.
    pub(crate) fn set_block_entity(&mut self, [x, y, z]: Pos, nbt: Vec<u8>) {
        let Some(entry) = self.entries.get_mut(&ChunkPos::of_block(x, z)) else {
            return;
        };
        let Some(chunk) = entry.chunk.as_mut() else {
            return;
        };
        let pos = BlockPos { x, y, z };
        let chunk: &mut Chunk = Arc::make_mut(chunk);
        chunk
            .block_entities
            .insert(pos, orewyn_world::BlockEntity { pos, nbt });
        entry.version += 1;
        entry.written = true;
    }

    /// The y of the first block below `pos` in its column that counts for `kind`.
    fn top_below(&self, kind: HeightmapKind, [x, y, z]: Pos) -> Option<i32> {
        let registry = self.settings.blocks.as_ref()?;
        let min = self.settings.dimension.min_y;
        (min..y).rev().find(|at| {
            self.state([x, *at, z])
                .is_some_and(|s| counts(kind, registry.is_air(s), self.traits(s)))
        })
    }
}

/// A heightmap value is the height above the bottom of the first free block.
fn update_heights(
    chunk: &mut Chunk,
    [x, y, z]: Pos,
    kinds: &[(HeightmapKind, bool)],
    below: &[(HeightmapKind, Option<i32>)],
) {
    let min = chunk.dimension.min_y;
    let (Ok(cx), Ok(cz)) = (usize::try_from(x & 15), usize::try_from(z & 15)) else {
        return;
    };
    for (kind, matches) in kinds {
        let Some(mut map) = chunk.heightmaps.map(*kind).copied() else {
            continue;
        };
        let at = cz * 16 + cx;
        let Some(value) = map.get_mut(at) else {
            continue;
        };
        let here = u16::try_from(y - min + 1).unwrap_or(0);
        if *matches {
            *value = (*value).max(here);
        } else if *value == here {
            let top = below.iter().find(|(k, _)| k == kind).and_then(|(_, t)| *t);
            *value = top.map_or(0, |t| u16::try_from(t - min + 1).unwrap_or(0));
        }
        chunk.heightmaps.set_map(*kind, map);
    }
}
