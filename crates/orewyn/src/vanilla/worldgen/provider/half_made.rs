//! Old chunks that their version left half made: they keep their terrain, get the features
//! they never had, and the fluids and leaves where their terrain meets new terrain are ticked,
//! as `Blender.generateBorderTicks` marks them.

use orewyn_shared::world::provider::OldChunk;
use orewyn_shared::world::ticks::{SavedTick, TickPriority};
use orewyn_shared::world::{BlockPos, Chunk, HeightmapKind, Status};

use super::VanillaGenerator;
use crate::vanilla::worldgen::features::{Region, fluid_name};
use crate::wire::{NbtCompound, encode_to_vec};

/// The key that makes a stored chunk old.
const BLENDING_DATA: &str = "blending_data";

/// Whether the old chunk still lacks its features.
pub(super) fn half_made(old: &OldChunk) -> bool {
    old.chunk.status < Status::Features
}

/// `opaque` with the blending data of `stored`, so that a half-made old chunk stays old after
/// it is decorated and saved.
pub(super) fn keep_blending_data(stored: &[u8], opaque: Vec<u8>) -> Result<Vec<u8>, String> {
    let read = |mut bytes: &[u8]| {
        if bytes.is_empty() {
            return Ok(NbtCompound::new());
        }
        NbtCompound::decode_stored(&mut bytes).map_err(|e| format!("opaque part: {e}"))
    };
    let Some(data) = read(stored)?.get(BLENDING_DATA).cloned() else {
        return Ok(opaque);
    };
    let mut out = read(&opaque)?;
    out.insert(BLENDING_DATA, data);
    Ok(encode_to_vec(&out))
}

/// The positions of a chunk that vanilla marks: the layers at the bottom and the top of the
/// old terrain, and up to the surface each side that faces a new chunk.
fn border(
    old: &OldChunk,
    new_sides: &[(i32, i32)],
    surface: impl Fn(usize, usize) -> i32,
) -> Vec<[i32; 3]> {
    let (min, max) = (old.min_section * 16, old.max_section * 16 - 1);
    let (x0, z0) = (old.chunk.pos.x * 16, old.chunk.pos.z * 16);
    let mut out = Vec::new();
    for (x, z) in (0..16).flat_map(|x| (0..16).map(move |z| (x, z))) {
        out.extend([min - 1, min, max, max + 1].map(|y| [x0 + x, y, z0 + z]));
    }
    for &(dx, dz) in new_sides {
        for along in 0..16 {
            let x = match dx {
                -1 => 0,
                1 => 15,
                _ => along,
            };
            let z = match dz {
                -1 => 0,
                1 => 15,
                _ => along,
            };
            let top = max.min(surface(x, z));
            let at = |v: usize| i32::try_from(v).unwrap_or(0);
            out.extend((min..=top).map(|y| [x0 + at(x), y, z0 + at(z)]));
        }
    }
    out
}

impl VanillaGenerator {
    /// Schedules the ticks of the fluids and leaves at the border of the half-made old chunk
    /// that `chunk` was decorated from.
    pub(super) fn border_ticks(&self, region: &Region, old: &OldChunk, chunk: &mut Chunk) {
        let (cx, cz) = (chunk.pos.x, chunk.pos.z);
        let new_sides: Vec<(i32, i32)> = [(-1, 0), (1, 0), (0, -1), (0, 1)]
            .into_iter()
            .filter(|(dx, dz)| self.old_chunk((cx + dx, cz + dz)).is_none())
            .collect();
        let min_y = chunk.dimension.min_y;
        let heights = chunk.heightmaps.map(HeightmapKind::MotionBlocking);
        // A heightmap holds the first free height above the lowest block.
        let surface = |x: usize, z: usize| {
            heights.map_or(min_y - 1, |h| min_y + i32::from(h[z * 16 + x]) - 1)
        };
        let registry = &region.shared.registry;
        let (mut blocks, mut fluids) = (Vec::new(), Vec::new());
        for [x, y, z] in border(old, &new_sides, surface) {
            let Some(state) = chunk.block(x, y, z) else {
                continue;
            };
            let tick = |name: &str, delay| SavedTick {
                pos: BlockPos { x, y, z },
                name: name.to_owned(),
                delay,
                priority: TickPriority::from_value(0),
            };
            let name = registry.name(state);
            if region.shared.blocks.contains("leaves", name) {
                blocks.push(tick(name, 1));
            }
            if let Some(fluid) = fluid_name(registry.flags(state)) {
                fluids.push(tick(fluid, 0));
            }
        }
        // The corners of two new sides are marked twice, and vanilla keeps one tick.
        for (ticks, list) in [
            (blocks, &mut chunk.ticks.blocks),
            (fluids, &mut chunk.ticks.fluids),
        ] {
            for tick in ticks {
                if !list
                    .iter()
                    .any(|t| t.pos == tick.pos && t.name == tick.name)
                {
                    list.push(tick);
                }
            }
        }
    }
}
