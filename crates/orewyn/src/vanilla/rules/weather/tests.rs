use crate::vanilla::worldgen::biome::BiomeTemperature;
use crate::vanilla::worldgen::random::LegacyRandom;

use super::*;
use crate::vanilla::rules::BlockPos;

mod ground;

fn random() -> LegacyRandom {
    LegacyRandom::new(42)
}

#[test]
fn lightning_strikes_the_rod_then_a_living_thing_then_the_ground() {
    let surface = BlockPos::new(1, 70, 2);
    let rod = BlockPos::new(5, 80, 6);
    let cow = [BlockPos::new(1, 71, 2)];
    let mut r = random();
    let above = BlockPos::new(5, 81, 6);
    assert_eq!(
        lightning_target(surface, Some(rod), &cow, -64, &mut r),
        above
    );
    assert_eq!(lightning_target(surface, None, &cow, -64, &mut r), cow[0]);
    assert_eq!(lightning_target(surface, None, &[], -64, &mut r), surface);
    let void = BlockPos::new(1, -65, 2);
    assert_eq!(
        lightning_target(void, None, &[], -64, &mut r),
        BlockPos::new(1, -63, 2)
    );
}

#[test]
fn a_chunk_is_struck_about_once_in_100_000_thunder_ticks() {
    let mut weather = Weather::default();
    weather.set_thunder(
        Some(5),
        &mut orewyn_shared::world::ticks::TickRandom::new(&[42]),
    );
    let levels = WeatherLevels::loaded(&weather);
    let mut r = random();
    let strikes = (0..2_000_000)
        .filter(|_| is_lightning_tick(&levels, &mut r))
        .count();
    assert!((8..=35).contains(&strikes), "{strikes}");
    assert!(!is_lightning_tick(&WeatherLevels::default(), &mut r));
}

#[test]
fn a_skeleton_trap_needs_mob_spawning_difficulty_and_no_rod() {
    let mut r = random();
    assert!(!skeleton_trap(false, 100.0, false, &mut r));
    assert!(skeleton_trap(true, 100.0, false, &mut r));
    assert!(!skeleton_trap(true, 100.0, true, &mut r));
    assert!(!skeleton_trap(true, 0.0, false, &mut r));
}
