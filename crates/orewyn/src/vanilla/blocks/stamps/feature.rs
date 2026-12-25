//! What `/place feature` places into the running world.
//!
//! `ponytail:` features of the vanilla data only, and the copy of the world holds plains as
//! its biome. Upgrade paths: the data packs of the world, and the biomes of its chunks.

use std::collections::BTreeSet;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Built;

use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::Library;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::plot::Plot;
use crate::vanilla::worldgen::random::WorldgenRandom;

/// How far above and below the origin a feature can write: a huge tree, a dripstone column.
const REACH: i32 = 96;

pub(super) fn place(
    world: World<'_>,
    library: &Library,
    name: &str,
    at: [i32; 3],
    seed: i64,
) -> Result<Option<Built>, String> {
    let unknown = || format!("There is no feature with type \"{name}\"");
    let found = library
        .configured_from(&serde_json::Value::String(name.to_owned()))
        .map_err(|_| unknown())?;
    let centre = ChunkPos::of_block(at[0], at[2]);
    // As vanilla: the chunk of the origin and the ones around it must be loaded.
    let around: BTreeSet<(i32, i32)> = (-1..=1)
        .flat_map(|x| (-1..=1).map(move |z| (centre.x + x, centre.z + z)))
        .collect();
    let chunks = around.into_iter().map(|(x, z)| ChunkPos { x, z });
    let extent = (at[1] - REACH, 2 * REACH);
    let mut plot = Plot::copy(world.view, library, extent, (centre, chunks), |_, state| {
        state
    });
    let mut random = WorldgenRandom::new(seed);
    let mut ctx = Ctx {
        region: &mut plot.region,
        random: &mut random,
        lib: library,
    };
    Ok(found.place(&mut ctx, at).then(|| plot.built(world.view)))
}
