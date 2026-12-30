//! The heightmaps of a chunk from its blocks, for chunks that have none: freshly generated
//! or upgraded from an older version.

use crate::world::{BlockRegistry, Chunk, ChunkSection, HeightmapKind, PaletteKind};

fn is_air(name: &str) -> bool {
    matches!(
        name,
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
    )
}

fn is_fluid(name: &str) -> bool {
    matches!(
        name,
        "minecraft:water" | "minecraft:lava" | "minecraft:bubble_column"
    )
}

/// What a block counts for in the heightmaps.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cover {
    Air,
    Fluid,
    Blocking,
}

fn cover(blocks: &BlockRegistry, id: u32) -> Cover {
    match blocks.block_name(id) {
        Some(name) if is_fluid(name) => Cover::Fluid,
        Some(name) if !is_air(name) => Cover::Blocking,
        _ => Cover::Air,
    }
}

/// The height of each column as far as it is known: 0 is not found yet.
struct Tops {
    surface: [u16; 256],
    floor: [u16; 256],
    /// The columns whose floor is not found.
    open: usize,
}

impl Tops {
    /// Takes the block of `column` whose top is `height` blocks above the bottom of the
    /// world. The blocks of a column come from the top down.
    fn see(&mut self, column: usize, height: u16, cover: Cover) {
        let (Some(surface), Some(floor)) =
            (self.surface.get_mut(column), self.floor.get_mut(column))
        else {
            return;
        };
        if cover == Cover::Air || *floor != 0 {
            return;
        }
        if *surface == 0 {
            *surface = height;
        }
        if cover == Cover::Blocking {
            *floor = height;
            self.open -= 1;
        }
    }

    /// Takes a section whose lowest blocks are `bottom` blocks above the bottom of the world.
    fn see_section(&mut self, section: &ChunkSection, bottom: u16, blocks: &BlockRegistry) {
        let first = section.blocks.get(0);
        // Neighbours are mostly equal, so a name is looked up only when the state changes.
        let mut last = (first, cover(blocks, first));
        if section.blocks.kind() == PaletteKind::Single {
            if last.1 != Cover::Air {
                (0..256).for_each(|column| self.see(column, bottom + 16, last.1));
            }
            return;
        }
        let states = section.blocks.values();
        let (layers, _) = states.as_chunks::<256>();
        for (y, layer) in (0..16_u16).zip(layers).rev() {
            for (column, &id) in layer.iter().enumerate() {
                if id != last.0 {
                    last = (id, cover(blocks, id));
                }
                self.see(column, bottom + y + 1, last.1);
            }
        }
    }
}

impl Chunk {
    /// Sets all six heightmaps from the block names.
    // ponytail: air is free; for the ocean floor, fluids are free too and everything else
    // blocks. That is right for cubes and fluids. Upgrade path: collision and leaf data from
    // the block report.
    pub fn prime_heightmaps(&mut self, blocks: &BlockRegistry) {
        let mut tops = Tops {
            surface: [0; 256],
            floor: [0; 256],
            open: 256,
        };
        for (index, section) in self.sections.iter().enumerate().rev() {
            if tops.open == 0 {
                break;
            }
            let bottom = u16::try_from(index * 16).unwrap_or(0);
            tops.see_section(section, bottom, blocks);
        }
        // Motion blocking counts a fluid as blocking, so it follows the surface.
        for (kind, map) in [
            (HeightmapKind::WorldSurfaceWg, &tops.surface),
            (HeightmapKind::WorldSurface, &tops.surface),
            (HeightmapKind::MotionBlocking, &tops.surface),
            (HeightmapKind::MotionBlockingNoLeaves, &tops.surface),
            (HeightmapKind::OceanFloorWg, &tops.floor),
            (HeightmapKind::OceanFloor, &tops.floor),
        ] {
            self.heightmaps.set_map(kind, *map);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::world::{
        BlockRegistry, Chunk, ChunkPos, Dimension, Formats, HeightmapKind, Strategy,
    };

    /// Each column takes its highest block that is not air. The ocean floor takes the highest
    /// that is no fluid either. Sections of one state and of several both count.
    #[test]
    fn the_heightmaps_stand_on_the_highest_block() {
        let blocks = BlockRegistry::from_report(
            r#"{"minecraft:air":{"states":[{"id":0,"default":true}]},
                 "minecraft:stone":{"states":[{"id":1,"default":true}]},
                 "minecraft:water":{"states":[{"id":2,"default":true}]}}"#,
        )
        .expect("a block report");
        let formats = Formats {
            blocks: Strategy::Blocks { global_bits: 2 },
            biomes: Strategy::Biomes { global_bits: 1 },
        };
        let dimension = Dimension::OVERWORLD;
        let mut chunk = Chunk::empty(ChunkPos { x: -1, z: 2 }, dimension, formats, 0, 0);
        let (x0, z0, min) = (-16, 32, dimension.min_y);
        // Water fills the second section, over stone at the bottom of one column.
        for x in 0..16 {
            for z in 0..16 {
                for y in 16..32 {
                    chunk.set_block(x0 + x, min + y, z0 + z, 2);
                }
            }
        }
        chunk.set_block(x0 + 3, min, z0 + 5, 1);
        chunk.set_block(x0 + 1, min + 40, z0, 1);
        chunk.prime_heightmaps(&blocks);
        let at = |kind, column: usize| chunk.heightmaps.map(kind).map(|map| map[column]);
        assert_eq!(at(HeightmapKind::WorldSurface, 0), Some(32));
        assert_eq!(at(HeightmapKind::OceanFloor, 0), Some(0));
        assert_eq!(at(HeightmapKind::OceanFloor, 5 * 16 + 3), Some(1));
        assert_eq!(at(HeightmapKind::MotionBlocking, 1), Some(41));
        assert_eq!(at(HeightmapKind::OceanFloorWg, 1), Some(41));
    }
}
