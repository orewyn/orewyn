//! A world drawn as ASCII layers, for tests and benchmarks.

use orewyn_shared::world::BlockPos;

use super::{PathBlock, PathWorld};

/// A small world from layers of text: layer `y`, row `z`, column `x`.
///
/// `#` stone, `.` or space air, `~` water, `L` lava, `F` fence, `f` fire,
/// `_` slab, `D` closed wooden door, `C` cactus. Everything outside the
/// layers is air. An unknown character is stone.
#[derive(Debug, Clone)]
pub struct MapWorld {
    size: [usize; 3],
    blocks: Vec<PathBlock>,
}

impl MapWorld {
    /// A world from layers, the first one at y 0.
    #[must_use]
    pub fn new(layers: &[&[&str]]) -> Self {
        let sy = layers.len();
        let sz = layers.iter().map(|l| l.len()).max().unwrap_or(0);
        let rows = layers.iter().flat_map(|l| l.iter());
        let sx = rows.map(|r| r.len()).max().unwrap_or(0);
        let mut world = Self {
            size: [sx, sy, sz],
            blocks: vec![PathBlock::AIR; sx * sy * sz],
        };
        for (y, layer) in layers.iter().enumerate() {
            for (z, row) in layer.iter().enumerate() {
                for (x, c) in row.bytes().enumerate() {
                    world.blocks[(y * sz + z) * sx + x] = block_of(c);
                }
            }
        }
        world
    }

    /// Replaces the block at `pos`; ignored outside the layers.
    pub fn set(&mut self, pos: BlockPos, block: PathBlock) {
        if let Some(i) = self.index(pos) {
            self.blocks[i] = block;
        }
    }

    fn index(&self, pos: BlockPos) -> Option<usize> {
        let [sx, sy, sz] = self.size;
        let x = usize::try_from(pos.x).ok().filter(|&v| v < sx)?;
        let y = usize::try_from(pos.y).ok().filter(|&v| v < sy)?;
        let z = usize::try_from(pos.z).ok().filter(|&v| v < sz)?;
        Some((y * sz + z) * sx + x)
    }
}

const fn block_of(c: u8) -> PathBlock {
    match c {
        b'.' | b' ' => PathBlock::AIR,
        b'~' => PathBlock::WATER,
        b'L' => PathBlock::LAVA,
        b'F' => PathBlock::FENCE,
        b'f' => PathBlock::FIRE,
        b'_' => PathBlock::SLAB,
        b'D' => PathBlock::WOOD_DOOR,
        b'C' => PathBlock::CACTUS,
        _ => PathBlock::STONE,
    }
}

impl PathWorld for MapWorld {
    fn min_y(&self) -> i32 {
        0
    }

    fn max_y(&self) -> i32 {
        255
    }

    fn block(&self, pos: BlockPos) -> PathBlock {
        self.index(pos).map_or(PathBlock::AIR, |i| self.blocks[i])
    }
}
