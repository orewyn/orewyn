//! Which heightmaps follow a write during decoration, what the block flags say about fluids and
//!

use crate::vanilla::worldgen::math::java;
use std::path::Path;
use std::sync::Arc;

use orewyn_shared::world::Dimension;

use super::{ChunkData, Region, Shared};
use crate::vanilla::worldgen::biome::ChunkBiomes;
use crate::vanilla::worldgen::features::heightmap::Heightmap;
use crate::vanilla::worldgen::features::registry::flag;
use crate::vanilla::worldgen::features::survive::can_survive;
use crate::vanilla::worldgen::state::Anchors;

fn shared() -> Option<Arc<Shared>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.exists() {
        eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
        return None;
    }
    Some(Arc::new(
        Shared::load(&dir, &orewyn_datapack::Content::vanilla(&dir).unwrap().tags).unwrap(),
    ))
}

/// A region of one chunk of air.
fn air_region(shared: Arc<Shared>) -> Region {
    let extent = Dimension::OVERWORLD;
    let biomes = ChunkBiomes::new((0, 0), (extent.min_y, extent.height), 0, |_, _, _| {
        Arc::from("minecraft:plains")
    });
    let air = shared.registry.default_state("minecraft:air").unwrap();
    let states = vec![air; java::index(extent.height) * 256];
    let mut region = Region::new(shared, 0, extent, Anchors::OVERWORLD);
    region.insert((0, 0), ChunkData::new(states, Arc::new(biomes)));
    region
}

/// The terrain status and later keep the final heightmaps, not the `_WG` ones.
#[test]
fn a_write_moves_the_final_heightmaps_and_not_the_worldgen_ones() {
    let Some(shared) = shared() else { return };
    let stone = shared.registry.default_state("minecraft:stone").unwrap();
    let extent = Dimension::OVERWORLD;
    let mut region = air_region(shared);
    let floor = region.height(Heightmap::OceanFloor, 0, 0);
    assert!(region.set(0, 70, 0, stone));
    assert_eq!(floor, extent.min_y);
    assert_eq!(region.height(Heightmap::OceanFloor, 0, 0), 71);
    assert_eq!(region.height(Heightmap::OceanFloorWg, 0, 0), extent.min_y);
    assert_eq!(region.height(Heightmap::WorldSurfaceWg, 0, 0), extent.min_y);
}

/// The extracted flags once marked no fluid as lava, so features took lava for water.
#[test]
fn lava_is_flagged_as_lava_and_water_is_not() {
    let Some(shared) = shared() else { return };
    let registry = &shared.registry;
    let state = |name: &str| registry.default_state(name).unwrap();
    for (name, lava) in [("minecraft:lava", true), ("minecraft:water", false)] {
        assert!(registry.has(state(name), flag::FLUID), "{name}");
        assert_eq!(registry.has(state(name), flag::LAVA), lava, "{name}");
    }
    let flowing = registry.with(state("minecraft:lava"), "level", "3");
    assert!(registry.has(flowing, flag::LAVA));
}

/// A hanging propagule stands on the leaves above it, not on the soil below: the leaf update at a
/// tree's edge once removed it, so later trees placed others.
#[test]
fn a_hanging_propagule_survives_under_mangrove_leaves() {
    let Some(shared) = shared() else { return };
    let registry = &shared.registry;
    let leaves = registry.default_state("minecraft:mangrove_leaves").unwrap();
    let propagule = registry
        .default_state("minecraft:mangrove_propagule")
        .unwrap();
    let hanging = registry.with(propagule, "hanging", "true");
    let mut region = air_region(shared);
    region.set(1, 71, 1, leaves);
    region.set(1, 70, 1, hanging);
    assert!(can_survive(&region, hanging, [1, 70, 1]));
    assert!(!can_survive(&region, hanging, [1, 60, 1]));
}
