//! When and where lightning strikes.

use crate::vanilla::worldgen::random::RandomSource;

use super::WeatherLevels;
use crate::vanilla::rules::BlockPos;

/// Whether a chunk gets a strike this tick: rain, thunder and one chance in 100,000.
pub fn is_lightning_tick(levels: &WeatherLevels, random: &mut impl RandomSource) -> bool {
    levels.is_raining() && levels.is_thundering() && random.next_int_bounded(100_000) == 0
}

/// Where a strike lands, given the facts about the picked column.
///
/// `surface` is the first free block above the motion-blocking heightmap of the
/// picked block. `rod` is the nearest lightning rod within 128 blocks that is
/// the highest block of its column. `exposed` holds the positions of the living
/// entities that see the sky, in the box from `surface` to the top of the
/// world, grown by 3. `min_y` is the lowest block of the dimension.
///
/// The strike still needs rain at the returned block to happen.
pub fn lightning_target(
    surface: BlockPos,
    rod: Option<BlockPos>,
    exposed: &[BlockPos],
    min_y: i32,
    random: &mut impl RandomSource,
) -> BlockPos {
    if let Some(rod) = rod {
        return BlockPos::new(rod.x, rod.y + 1, rod.z);
    }
    if !exposed.is_empty() {
        let bound = i32::try_from(exposed.len()).unwrap_or(i32::MAX);
        let pick = usize::try_from(random.next_int_bounded(bound)).ok();
        if let Some(target) = pick.and_then(|i| exposed.get(i)) {
            return *target;
        }
    }
    if surface.y == min_y - 1 {
        return BlockPos::new(surface.x, surface.y + 2, surface.z);
    }
    surface
}

/// Whether a strike brings a skeleton horse trap. Such a strike does no harm.
///
/// `difficulty` is the effective (regional) difficulty at the target;
/// `on_rod` says that the block below is a lightning rod.
pub fn skeleton_trap(
    spawn_mobs: bool,
    difficulty: f32,
    on_rod: bool,
    random: &mut impl RandomSource,
) -> bool {
    spawn_mobs && random.next_double() < f64::from(difficulty) * 0.01 && !on_rod
}
