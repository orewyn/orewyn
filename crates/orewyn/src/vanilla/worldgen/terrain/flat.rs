//! `FlatLevelSource`: the terrain of a flat world, the same layers in every column.

use orewyn_shared::world::Dimension;
use orewyn_shared::world::preset::Flat;

use super::{Block, Cell, ChunkBuffer, NoiseColumn};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::state::Anchors;

/// The sea level of a flat world (`FlatLevelSource.getSeaLevel`).
const SEA_LEVEL: i32 = -63;
/// Its `getGenDepth`, from `getMinY`, which is 0 although the layers start at the bottom of
/// the level.
const GEN_DEPTH: i32 = 384;

/// The layers of one flat world.
pub(super) struct Layers {
    /// The settings that made them.
    pub(super) settings: Flat,
    /// The block of each height, from the bottom of the level up.
    blocks: Vec<Block>,
}

impl Layers {
    pub(super) fn new(settings: &Flat) -> Self {
        // ponytail: every layer is terrain. Vanilla places a layer that does not block motion
        // (snow, redstone wire) after the features instead. Upgrade path: a fill step for them.
        let blocks = settings
            .layers
            .iter()
            .flat_map(|l| {
                let block = Block::new(&l.block);
                std::iter::repeat_n(block, usize::try_from(l.height).unwrap_or(0))
            })
            .collect();
        Self {
            settings: settings.clone(),
            blocks,
        }
    }

    /// The heights that vertical anchors resolve against in a level of `dimension`.
    pub(super) fn anchors(dimension: Dimension) -> Anchors {
        let min_y = dimension.min_y.max(0);
        Anchors {
            min_y,
            height: dimension.height.min(GEN_DEPTH),
            sea_level: SEA_LEVEL,
        }
    }

    /// The terrain of a chunk.
    pub(super) fn chunk(&self, dimension: Dimension) -> ChunkBuffer {
        let mut chunk = ChunkBuffer::new(dimension.min_y, java::index(dimension.height));
        for (y, &block) in (dimension.min_y..).zip(&self.blocks) {
            if block.is_air() {
                continue;
            }
            for x in 0..16 {
                for z in 0..16 {
                    chunk.set(x, y, z, block);
                }
            }
        }
        chunk
    }

    /// The column that structures read for heights.
    pub(super) fn column(&self, dimension: Dimension) -> NoiseColumn {
        let mut column = NoiseColumn::new(dimension.min_y, java::index(dimension.height));
        for (i, (&block, cell)) in self.blocks.iter().zip(&mut column.cells).enumerate() {
            if block.is_air() {
                continue;
            }
            let fluid = ["minecraft:water", "minecraft:lava"]
                .iter()
                .any(|name| block.as_str().starts_with(name));
            *cell = if fluid {
                Cell::Block(block)
            } else {
                Cell::Solid
            };
            column.top_index_y = java::count(i);
        }
        column
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layers_fill_a_column_from_the_bottom() {
        let layers = Layers::new(&Flat::default());
        let chunk = layers.chunk(Dimension::OVERWORLD);
        assert_eq!(chunk.get(3, -64, 5), Block::new("minecraft:bedrock"));
        assert_eq!(chunk.get(3, -61, 5), Block::new("minecraft:grass_block"));
        assert_eq!(chunk.get(3, -60, 5), Block::air());
        assert_eq!(layers.column(Dimension::OVERWORLD).top_block_y(), -61);
    }
}
