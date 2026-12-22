//! The heightmaps of a chunk of terrain, read from its chunk sections from the top.

use loam_world::{BlockRegistry, Chunk, HeightmapKind, PaletteKind};

/// What a block state is to a heightmap.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Air,
    Fluid,
    Solid,
}

// ponytail: air is free; for the ocean floor and motion blocking, fluids are free and
// everything else blocks. That is right for terrain, where the only blocks are cubes and fluids.
// Upgrade path: collision and leaf data from the block report once features place plants.
fn class_of(blocks: &BlockRegistry, id: u32) -> Class {
    match blocks.block_name(id).unwrap_or("minecraft:air") {
        "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" => Class::Air,
        "minecraft:water" | "minecraft:lava" | "minecraft:bubble_column" => Class::Fluid,
        _ => Class::Solid,
    }
}

/// The classes of the states seen so far: a chunk has few different ones.
struct Classes<'a> {
    blocks: &'a BlockRegistry,
    known: Vec<(u32, Class)>,
    last: (u32, Class),
}

impl Classes<'_> {
    fn of(&mut self, id: u32) -> Class {
        if id != self.last.0 {
            let known = self.known.iter().find(|(k, _)| *k == id).map(|(_, c)| *c);
            let class = known.unwrap_or_else(|| {
                let class = class_of(self.blocks, id);
                self.known.push((id, class));
                class
            });
            self.last = (id, class);
        }
        self.last.1
    }
}

/// The heights of one column: one above the highest block that is not air, and one above the
/// highest that is neither air nor fluid, both counted from the lowest block; 0 for none.
fn column(chunk: &Chunk, classes: &mut Classes, x: usize, z: usize) -> (u16, u16) {
    let mut surface = None;
    for (s, section) in chunk.sections.iter().enumerate().rev() {
        let top = if section.blocks.kind() == PaletteKind::Single {
            // One state for the whole section: its top block decides, or none does.
            0
        } else {
            15
        };
        for y in (0..=top).rev() {
            let class = classes.of(section.block(x, y, z));
            if class == Class::Air {
                continue;
            }
            // A section of one state stands for its 16 layers, so the top one is the height.
            let y = if top == 0 { 15 } else { y };
            let height = u16::try_from(s * 16 + y + 1).unwrap_or(0);
            let surface = *surface.get_or_insert(height);
            if class == Class::Solid {
                return (surface, height);
            }
        }
    }
    (surface.unwrap_or(0), 0)
}

/// The heightmaps of a chunk, from its blocks.
pub(super) fn heightmaps(chunk: &mut Chunk, blocks: &BlockRegistry) {
    let mut classes = Classes {
        blocks,
        known: Vec::new(),
        last: (0, class_of(blocks, 0)),
    };
    let mut surface = [0_u16; 256];
    let mut floor = [0_u16; 256];
    for z in 0..16 {
        for x in 0..16 {
            (surface[z * 16 + x], floor[z * 16 + x]) = column(chunk, &mut classes, x, z);
        }
    }
    // Motion blocking counts a fluid as blocking, so it follows the surface.
    for kind in [
        HeightmapKind::WorldSurfaceWg,
        HeightmapKind::WorldSurface,
        HeightmapKind::MotionBlocking,
        HeightmapKind::MotionBlockingNoLeaves,
    ] {
        chunk.heightmaps.set_map(kind, surface);
    }
    for kind in [HeightmapKind::OceanFloorWg, HeightmapKind::OceanFloor] {
        chunk.heightmaps.set_map(kind, floor);
    }
}
