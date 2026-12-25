//! Runs a tree feature on a copy of the 3 by 3 chunks around the sapling.

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use crate::vanilla::blocks::families::growth::Cx;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::plot::{Plot, full_first};
use crate::vanilla::worldgen::features::{Library, State};
use crate::vanilla::worldgen::random::WorldgenRandom;

/// The blocks below and above the sapling that the copy holds: the roots and the tallest tree.
const BELOW: i32 = 16;
const HEIGHT: i32 = 64;

/// What stays where a sapling is taken away: water where it stood in water.
fn left(cx: Cx<'_>, state: State) -> State {
    if cx.w.prop(state, "waterlogged") == "true" {
        cx.default_of("minecraft:water")
    } else {
        cx.w.data.air
    }
}

/// Runs `place` on a copy of the world around `origin`, with the blocks of `cleared` gone.
/// Returns the blocks to set, the full blocks first so that what hangs on them stays; nothing
/// when `place` did nothing or a block fell outside the world.
pub(crate) fn run(
    cx: Cx<'_>,
    library: &Library,
    origin: Pos,
    cleared: &[Pos],
    seed: i64,
    place: impl FnOnce(&mut Ctx) -> bool,
) -> Vec<(Pos, State)> {
    let centre = ChunkPos::of_block(origin[0], origin[2]);
    let around = (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z)));
    let chunks = around.map(|(dx, dz)| ChunkPos {
        x: centre.x + dx,
        z: centre.z + dz,
    });
    let extent = (origin[1] - BELOW, HEIGHT);
    let mut plot = Plot::copy(
        cx.w.view,
        library,
        extent,
        (centre, chunks),
        |pos, state| {
            if cleared.contains(&pos) {
                left(cx, state)
            } else {
                state
            }
        },
    );
    let mut random = WorldgenRandom::new(seed);
    let mut ctx = Ctx {
        region: &mut plot.region,
        random: &mut random,
        lib: library,
    };
    if !place(&mut ctx) {
        return Vec::new();
    }
    let (mut blocks, lost) = plot.changes(cx.w.view);
    if lost {
        return Vec::new();
    }
    full_first(&library.shared.registry, &mut blocks);
    blocks
}

/// [`run`] for one feature of the data, such as `oak`, placed at `origin`.
pub(crate) fn feature(
    cx: Cx<'_>,
    library: &Library,
    name: &str,
    origin: Pos,
    cleared: &[Pos],
    seed: i64,
) -> Vec<(Pos, State)> {
    let name = serde_json::Value::String(format!("minecraft:{name}"));
    // A test grows each kind of tree, so a feature that cannot be read does not get this far.
    let Ok(found) = library.configured_from(&name) else {
        return Vec::new();
    };
    run(cx, library, origin, cleared, seed, |ctx| {
        found.place(ctx, origin)
    })
}
