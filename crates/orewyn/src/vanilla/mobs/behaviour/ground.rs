//! Where a mob can stand.

use orewyn_shared::world::mobs::MobWorld;

/// Where a mob stands at or above `at`: on a solid block, out of water.
pub(super) fn standing(world: &dyn MobWorld, [x, y, z]: [i32; 3]) -> Option<[i32; 3]> {
    let y = (y..y + 8).find(|&y| !world.solid([x, y, z].into()))?;
    (world.solid([x, y - 1, z].into()) && !world.water([x, y, z].into())).then_some([x, y, z])
}

/// Whether a mob that jumps to `at` lands on a solid block, with two blocks of air.
fn room(world: &dyn MobWorld, [x, y, z]: [i32; 3]) -> bool {
    let free = |y| !world.solid([x, y, z].into()) && !world.water([x, y, z].into());
    world.solid([x, y - 1, z].into()) && free(y) && free(y + 1)
}

/// The first of the places that has room, and the middle of its floor.
pub(super) fn landing(world: &dyn MobWorld, places: &[[i32; 3]]) -> Option<[f64; 3]> {
    let [x, y, z] = places.iter().copied().find(|&at| room(world, at))?;
    Some([f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5])
}
