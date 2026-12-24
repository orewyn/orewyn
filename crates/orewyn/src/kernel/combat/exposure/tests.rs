use super::*;

/// The ticks, counted from 1, in which each hit of a type happens.
fn hits(at: Surroundings, ticks: u64, kind: &str) -> Vec<u64> {
    let mut exposure = Exposure::default();
    (1..=ticks)
        .filter(|&age| exposure.tick(&at, age).iter().any(|h| h.0 == kind))
        .collect()
}

#[test]
fn drowning_starts_after_the_air_and_repeats_each_second() {
    let under = Surroundings {
        eyes_in_water: true,
        water: true,
        ..Surroundings::default()
    };
    assert_eq!(hits(under, 360, "drown"), [320, 340, 360]);
}

#[test]
fn air_comes_back_four_ticks_at_a_time() {
    let mut exposure = Exposure {
        air: 290,
        ..Exposure::default()
    };
    exposure.tick(&Surroundings::default(), 1);
    assert_eq!(exposure.air, 294);
}

#[test]
fn fire_catches_after_a_second_and_burns_after_it() {
    let fire = Surroundings {
        fire: Some(1.0),
        ..Surroundings::default()
    };
    let mut exposure = Exposure::default();
    for age in 1..20 {
        exposure.tick(&fire, age);
        assert!(!exposure.burning(), "tick {age}");
    }
    exposure.tick(&fire, 20);
    assert_eq!(exposure.fire, 160);
    let out: Vec<u64> = (21..=200)
        .filter(|&age| !exposure.tick(&Surroundings::default(), age).is_empty())
        .collect();
    assert_eq!(out, [21, 41, 61, 81, 101, 121, 141, 161]);
}

#[test]
fn standing_in_fire_burns_only_now_and_then() {
    let fire = Surroundings {
        fire: Some(1.0),
        ..Surroundings::default()
    };
    let burns = hits(fire, 200, "on_fire").len();
    assert!(burns < 30, "{burns}");
}

#[test]
fn water_puts_the_fire_out() {
    let mut exposure = Exposure {
        fire: 100,
        ..Exposure::default()
    };
    let water = Surroundings {
        water: true,
        ..Surroundings::default()
    };
    exposure.tick(&water, 1);
    assert!(!exposure.burning());
}

#[test]
fn powder_snow_freezes_through_and_leather_keeps_the_cold_out() {
    let snow = Surroundings {
        powder_snow: true,
        ..Surroundings::default()
    };
    assert_eq!(hits(snow, 240, "freeze"), [160, 200, 240]);
    let warm = Surroundings { warm: true, ..snow };
    assert!(hits(warm, 400, "freeze").is_empty());
}

#[test]
fn water_breathing_keeps_the_air_and_the_nautilus_does_not_refill_it() {
    let mut exposure = Exposure {
        air: 100,
        ..Exposure::default()
    };
    let mut at = Surroundings {
        eyes_in_water: true,
        water_breathing: true,
        holds_air: true,
        ..Surroundings::default()
    };
    exposure.tick(&at, 1);
    assert_eq!(exposure.air, 100);
    at.holds_air = false;
    exposure.tick(&at, 2);
    assert_eq!(exposure.air, 104);
}

#[test]
fn a_block_that_suffocates_keeps_the_border_from_hurting() {
    let outside = Surroundings {
        border: Some(3.0),
        ..Surroundings::default()
    };
    assert_eq!(
        Exposure::default().tick(&outside, 1),
        [("outside_border", 3.0)]
    );
    let buried = Surroundings {
        suffocating: true,
        ..outside
    };
    assert_eq!(Exposure::default().tick(&buried, 1), [("in_wall", 1.0)]);
}

#[test]
fn rain_puts_a_burning_player_out() {
    let mut exposure = Exposure {
        fire: 100,
        ..Exposure::default()
    };
    let rain = Surroundings {
        rain: true,
        ..Surroundings::default()
    };
    exposure.tick(&rain, 0);
    assert!(!exposure.burning());
}
