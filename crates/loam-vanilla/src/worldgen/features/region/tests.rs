//! Which heightmaps follow a write during decoration.

use std::path::Path;
use std::sync::Arc;

use loam_world::Dimension;

use super::{ChunkData, Region, Shared};
use crate::worldgen::biome::ChunkBiomes;
use crate::worldgen::features::heightmap::Heightmap;
use crate::worldgen::state::Anchors;

/// `ChunkStatus.TERRAIN` and later keep the final heightmaps, not the `_WG` ones.
#[test]
fn a_write_moves_the_final_heightmaps_and_not_the_worldgen_ones() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.exists() {
        eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
        return;
    }
    let shared = Arc::new(Shared::load(&dir).unwrap());
    let stone = shared.registry.default_state("minecraft:stone").unwrap();
    let extent = Dimension::OVERWORLD;
    let biomes = ChunkBiomes::new((0, 0), (extent.min_y, extent.height), 0, |_, _, _| {
        Arc::from("minecraft:plains")
    });
    let air = shared.registry.default_state("minecraft:air").unwrap();
    let states = vec![air; extent.height as usize * 256];
    let mut region = Region::new(shared, 0, extent, Anchors::OVERWORLD);
    region.insert((0, 0), ChunkData::new(states, Arc::new(biomes)));
    let floor = region.height(Heightmap::OceanFloor, 0, 0);
    assert!(region.set(0, 70, 0, stone));
    assert_eq!(floor, extent.min_y);
    assert_eq!(region.height(Heightmap::OceanFloor, 0, 0), 71);
    assert_eq!(region.height(Heightmap::OceanFloorWg, 0, 0), extent.min_y);
    assert_eq!(region.height(Heightmap::WorldSurfaceWg, 0, 0), extent.min_y);
}
