//! The view of a running world that a block hook reads.

use std::cell::Cell;

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::game_rules::GameRules;
use orewyn_shared::world::physics::BlockReader;
use orewyn_shared::world::{Chunk, ChunkPos, ChunkSection};

use super::world::WorldChunks;

/// The world as a [`BlockView`] that remembers the chunk and the chunk section of its last
/// read. A hook reads around one block, and physics around one body, so most reads are in that
/// section: they search no chunk map and clone no `Arc`. The view borrows the world, so no chunk
/// changes while it is held. Each thread makes its own.
pub struct Near<'a> {
    world: &'a WorldChunks,
    last: Cell<Option<&'a Chunk>>,
    /// The chunk section of the last read of a block, with its position in sections.
    section: Cell<Option<([i32; 3], &'a ChunkSection)>>,
}

impl WorldChunks {
    /// A [`Near`] view of the world, for one hook or one body.
    #[must_use]
    pub fn near(&self) -> Near<'_> {
        Near {
            world: self,
            last: Cell::new(None),
            section: Cell::new(None),
        }
    }
}

impl<'a> Near<'a> {
    /// The world that the view reads.
    pub(super) fn world(&self) -> &'a WorldChunks {
        self.world
    }

    /// The `full` chunk of the block column of `x` and `z`.
    pub(super) fn chunk(&self, x: i32, z: i32) -> Option<&'a Chunk> {
        let pos = ChunkPos::of_block(x, z);
        match self.last.get() {
            Some(last) if last.pos == pos => Some(last),
            _ => self.search(pos),
        }
    }

    /// Searches the chunk map. It is apart so that a read that finds its chunk saves no
    /// registers for the search.
    #[inline(never)]
    fn search(&self, pos: ChunkPos) -> Option<&'a Chunk> {
        let found = self.world.full_entry(pos)?;
        self.last.set(Some(found));
        Some(found)
    }

    /// The chunk section that holds a position of a `full` chunk.
    #[inline]
    fn section(&self, [x, y, z]: Pos) -> Option<&'a ChunkSection> {
        let at = [x >> 4, y >> 4, z >> 4];
        match self.section.get() {
            Some((last, section)) if last == at => Some(section),
            _ => self.enter([x, y, z], at),
        }
    }

    /// Finds the section of a position and remembers it.
    #[inline(never)]
    fn enter(&self, [x, y, z]: Pos, at: [i32; 3]) -> Option<&'a ChunkSection> {
        let found = self.chunk(x, z)?.section_at(y)?;
        self.section.set(Some((at, found)));
        Some(found)
    }
}

/// The place of a world coordinate inside its chunk section.
fn in_section(v: i32) -> usize {
    usize::try_from(v & 15).unwrap_or(0)
}

/// The stored sky light and block light of a chunk at a position, `None` where neither is known.
pub(super) fn light_of(chunk: &Chunk, [x, y, z]: Pos) -> Option<(u8, u8)> {
    let sky = chunk.light_at(true, x, y, z);
    let block = chunk.light_at(false, x, y, z);
    (sky.is_some() || block.is_some()).then(|| (sky.unwrap_or_default(), block.unwrap_or_default()))
}

impl BlockReader for Near<'_> {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        BlockView::state(self, [x, y, z])
    }
}

impl BlockView for Near<'_> {
    fn state(&self, pos: Pos) -> Option<u32> {
        let [x, y, z] = pos.map(in_section);
        Some(self.section(pos)?.block(x, y, z))
    }

    fn light(&self, pos: Pos) -> Option<(u8, u8)> {
        light_of(self.chunk(pos[0], pos[2])?, pos)
    }

    fn biome(&self, pos: Pos) -> Option<u32> {
        let [x, y, z] = pos.map(in_section);
        Some(self.section(pos)?.biome(x, y, z))
    }

    fn sky_darken(&self) -> u8 {
        self.world.sky_darken()
    }

    fn sun_angle(&self) -> f32 {
        self.world.sun_angle()
    }

    fn raining(&self) -> bool {
        self.world.raining()
    }

    fn motion_surface(&self, x: i32, z: i32) -> Option<i32> {
        self.world.motion_surface(x, z)
    }

    fn dimension_type(&self) -> &str {
        self.world.dimension_type()
    }

    fn eyeblossom_open(&self) -> Option<bool> {
        self.world.eyeblossom_open()
    }

    fn game_rules(&self) -> GameRules {
        self.world.game_rules()
    }
}
