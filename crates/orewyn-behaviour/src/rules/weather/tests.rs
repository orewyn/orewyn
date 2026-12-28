use crate::vanilla::worldgen::biome::BiomeTemperature;

use super::*;
use crate::vanilla::rules::BlockPos;

fn temperature(base: f32) -> BiomeTemperature {
    BiomeTemperature::new(base, false)
}

fn spot(y: i32, light: u8) -> Spot {
    Spot {
        pos: BlockPos::new(3, y, 9),
        sea_level: 63,
        inside_build_height: true,
        block_light: light,
    }
}

#[test]
fn water_freezes_from_the_edges_in_the_cold_and_dark() {
    let cold = temperature(0.0);
    assert!(freezes(cold, spot(63, 9), true, false));
    assert!(!freezes(cold, spot(63, 10), true, false), "too bright");
    assert!(!freezes(cold, spot(63, 0), false, false), "no water source");
    assert!(!freezes(cold, spot(63, 0), true, true), "open water");
    assert!(!freezes(temperature(0.8), spot(63, 0), true, false), "warm");
    // A mild biome is cold enough high above the sea.
    assert!(freezes(temperature(0.2), spot(200, 0), true, false));
}

#[test]
fn snow_grows_to_the_rule_and_no_higher_than_a_block() {
    let layers =
        |current, max| snow_layers(true, temperature(0.0), spot(70, 0), current, true, max);
    assert_eq!(layers(SnowSpot::Air, 1), Some(1));
    assert_eq!(layers(SnowSpot::Snow(1), 1), None);
    assert_eq!(layers(SnowSpot::Snow(2), 3), Some(3));
    assert_eq!(layers(SnowSpot::Snow(8), 100), None);
    assert_eq!(layers(SnowSpot::Air, 0), None);
    assert_eq!(layers(SnowSpot::Other, 8), None);
}

#[test]
fn snow_needs_snowfall_dark_and_a_floor() {
    let cold = temperature(0.0);
    let air = SnowSpot::Air;
    assert_eq!(snow_layers(false, cold, spot(70, 0), air, true, 1), None);
    assert_eq!(snow_layers(true, cold, spot(70, 10), air, true, 1), None);
    assert_eq!(snow_layers(true, cold, spot(70, 0), air, false, 1), None);
    assert_eq!(
        snow_layers(true, temperature(0.5), spot(70, 0), air, true, 1),
        None
    );
}

#[test]
fn a_warm_biome_gets_rain() {
    let pos = BlockPos::new(0, 70, 0);
    let falls = precipitation(true, temperature(0.8), pos, 63);
    assert_eq!(falls, Precipitation::Rain);
}
