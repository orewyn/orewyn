//! When and where lightning strikes, as vanilla's `ServerLevel.tickThunder`.

use super::WeatherLevels;
use crate::world::behaviour::Pos;
use crate::world::ticks::TickRandom;

/// Whether a chunk gets a strike this tick: rain, thunder and one chance in 100,000.
pub fn is_lightning_tick(levels: &WeatherLevels, random: &mut TickRandom) -> bool {
    levels.is_raining() && levels.is_thundering() && random.next_below(100_000) == 0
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
#[must_use]
pub fn lightning_target(
    surface: Pos,
    rod: Option<Pos>,
    exposed: &[Pos],
    min_y: i32,
    random: &mut TickRandom,
) -> Pos {
    if let Some([x, y, z]) = rod {
        return [x, y + 1, z];
    }
    let bound = u32::try_from(exposed.len()).unwrap_or(u32::MAX);
    let pick = usize::try_from(random.next_below(bound)).ok();
    if let Some(target) = pick.and_then(|i| exposed.get(i)) {
        return *target;
    }
    let [x, y, z] = surface;
    if y == min_y - 1 {
        return [x, y + 2, z];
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
    random: &mut TickRandom,
) -> bool {
    // A number from 0 to 1 in millionths.
    let roll = f64::from(random.next_below(1_000_000)) / 1e6;
    spawn_mobs && roll < f64::from(difficulty) * 0.01 && !on_rod
}
