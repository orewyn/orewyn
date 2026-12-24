use crate::vanilla::worldgen::biome::BiomeTemperature;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

use super::*;
use crate::vanilla::rules::BlockPos;
use crate::vanilla::rules::game_rules::{ADVANCE_WEATHER, GameRules, RuleValue};

mod ground;

fn random() -> LegacyRandom {
    LegacyRandom::new(42)
}

fn run(ticks: usize, seed: i64) -> (Weather, WeatherLevels, Vec<(usize, bool)>) {
    let (mut weather, mut levels) = (Weather::default(), WeatherLevels::default());
    let (rules, mut r) = (GameRules::default(), LegacyRandom::new(seed));
    let mut rain = Vec::new();
    for t in 0..ticks {
        if let Some(on) = tick(&mut weather, &mut levels, &rules, &mut r).raining {
            rain.push((t, on));
        }
    }
    (weather, levels, rain)
}

#[test]
fn the_first_tick_draws_the_delays_thunder_first() {
    let mut r = random();
    let thunder = r.next_int_between_inclusive(12_000, 180_000);
    let rain = r.next_int_between_inclusive(12_000, 180_000);
    let mut weather = Weather::default();
    weather.advance(&mut random());
    assert_eq!((weather.thunder_time, weather.rain_time), (thunder, rain));
    assert!(!weather.raining && !weather.thundering);
}

#[test]
fn rain_starts_after_its_delay_and_fades_in() {
    let mut r = random();
    let _thunder = r.next_int_between_inclusive(12_000, 180_000);
    let delay = usize::try_from(r.next_int_between_inclusive(12_000, 180_000)).unwrap();
    let (_, _, changes) = run(delay + 40, 42);
    // One tick draws, `delay` ticks count down (the last one already fades),
    // and the 20th step of 0.01 passes 0.2.
    assert_eq!(changes[0], (delay + 19, true));
}

#[test]
fn a_seed_gives_the_same_weather() {
    let a = run(400_000, 7);
    assert_eq!(a, run(400_000, 7));
    assert!(a.2.len() > 2, "rain came and went: {:?}", a.2);
    assert_ne!(a.2, run(400_000, 8).2);
}

#[test]
fn drawn_times_stay_in_vanilla_ranges() {
    let mut weather = Weather::default();
    let mut r = random();
    for _ in 0..2_000 {
        weather.set_rain(None, &mut r);
        assert!((12_000..=24_000).contains(&weather.rain_time));
        weather.set_thunder(None, &mut r);
        assert!((3_600..=15_600).contains(&weather.thunder_time));
        weather.set_clear(None, &mut r);
        assert!((12_000..=180_000).contains(&weather.clear_weather_time));
    }
}

#[test]
fn a_held_clear_sky_stops_rain_and_leaves_short_timers() {
    let mut weather = Weather::default();
    weather.set_thunder(Some(100), &mut random());
    weather.clear_weather_time = 2;
    weather.advance(&mut random());
    assert_eq!(weather.clear_weather_time, 1);
    assert_eq!((weather.raining, weather.thundering), (false, false));
    // Zero for weather that was on, so it draws a new delay; else one tick.
    assert_eq!((weather.rain_time, weather.thunder_time), (0, 0));
    weather.advance(&mut random());
    assert_eq!((weather.rain_time, weather.thunder_time), (1, 1));
}

#[test]
fn without_advance_weather_the_timers_hold_and_levels_still_fade() {
    let mut rules = GameRules::default();
    let _ = rules.set(ADVANCE_WEATHER.rule(), RuleValue::Bool(false));
    let mut weather = Weather::default();
    weather.set_thunder(Some(5), &mut random());
    let before = weather;
    let mut levels = WeatherLevels::default();
    for _ in 0..200 {
        tick(&mut weather, &mut levels, &rules, &mut random());
    }
    assert_eq!(weather, before);
    assert!(levels.is_raining() && levels.is_thundering());
    assert!((levels.rain() - 1.0).abs() < f32::EPSILON);
}

#[test]
fn a_loaded_world_is_at_full_levels() {
    let mut weather = Weather::default();
    assert_eq!(WeatherLevels::loaded(&weather), WeatherLevels::default());
    weather.set_thunder(Some(5), &mut random());
    assert!(WeatherLevels::loaded(&weather).is_thundering());
    weather.reset();
    assert_eq!(weather, Weather::default());
}

#[test]
fn only_an_open_sky_has_weather() {
    assert!(has_weather(true, false, false));
    assert!(!has_weather(false, false, false));
    assert!(!has_weather(true, true, false));
    assert!(!has_weather(true, false, true));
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
    weather.set_thunder(Some(5), &mut random());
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
