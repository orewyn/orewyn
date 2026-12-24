//! Hunger, healing, starvation and eating.

use orewyn::kernel::combat::{
    Difficulty, Effect, FoodData, Living, Starve, food, peaceful_regeneration,
};

use super::{close, hurt};

/// Ticks until the food data heals or starves, at most 100.
fn ticks_to(
    food: &mut FoodData,
    living: &mut Living,
    difficulty: Difficulty,
) -> (u32, Option<Starve>) {
    let health = living.health;
    for tick in 1..=100 {
        let starve = food.tick(living, difficulty, true);
        if starve.is_some() || living.health != health {
            return (tick, starve);
        }
    }
    (0, None)
}

#[test]
fn saturation_heals_fast_and_food_heals_slowly() {
    let mut living = hurt(10.0);
    let mut fed = FoodData::default();
    assert_eq!(
        ticks_to(&mut fed, &mut living, Difficulty::Normal),
        (10, None)
    );
    close(living.health, 10.0 + 5.0 / 6.0);
    close(fed.exhaustion, 5.0);

    let mut living = hurt(10.0);
    let mut plain = FoodData {
        food: 18,
        saturation: 0.0,
        ..FoodData::default()
    };
    assert_eq!(
        ticks_to(&mut plain, &mut living, Difficulty::Normal),
        (80, None)
    );
    assert_eq!((living.health, plain.exhaustion), (11.0, 6.0));

    plain.food = 17;
    assert_eq!(ticks_to(&mut plain, &mut living, Difficulty::Peaceful).0, 0);
    let mut off = FoodData::default();
    for _ in 0..100 {
        assert_eq!(off.tick(&mut living, Difficulty::Normal, false), None);
    }
    assert_eq!(living.health, 11.0);
}

#[test]
fn exhaustion_takes_saturation_then_food() {
    let mut living = hurt(20.0);
    let mut data = FoodData {
        saturation: 1.0,
        ..FoodData::default()
    };
    for expected in [(20, 0.0), (19, 0.0)] {
        data.exhaust(4.5);
        data.tick(&mut living, Difficulty::Normal, true);
        assert_eq!((data.food, data.saturation), expected);
        data.exhaustion = 0.0;
    }
    data.exhaust(100.0);
    assert_eq!(data.exhaustion, 40.0);
    data.tick(&mut living, Difficulty::Peaceful, true);
    assert_eq!(data.food, 19);
}

#[test]
fn starvation_stops_at_a_health_that_depends_on_difficulty() {
    let starving = FoodData {
        food: 0,
        saturation: 0.0,
        ..FoodData::default()
    };
    for (difficulty, health, starves) in [
        (Difficulty::Easy, 11.0, true),
        (Difficulty::Easy, 10.0, false),
        (Difficulty::Normal, 2.0, true),
        (Difficulty::Normal, 1.0, false),
        (Difficulty::Hard, 1.0, true),
    ] {
        let got = ticks_to(&mut starving.clone(), &mut hurt(health), difficulty);
        let expected = if starves {
            (80, Some(Starve(1.0)))
        } else {
            (0, None)
        };
        assert_eq!(got, expected, "{difficulty:?} at {health}");
    }
}

#[test]
fn peaceful_refills_food_and_health() {
    let mut living = hurt(10.0);
    let mut data = FoodData {
        food: 10,
        saturation: 0.0,
        ..FoodData::default()
    };
    for age in 0..20 {
        peaceful_regeneration(&mut data, &mut living, age, true);
    }
    assert_eq!((living.health, data.food, data.saturation), (11.0, 12, 1.0));
}

#[test]
fn food_feeds_and_has_side_effects() {
    let mut living = hurt(20.0);
    let mut data = FoodData {
        food: 10,
        saturation: 0.0,
        ..FoodData::default()
    };
    food("minecraft:golden_carrot")
        .unwrap()
        .consume(&mut data, &mut living, 0.0);
    assert_eq!(data.food, 16);
    close(data.saturation, 14.4);

    let flesh = food("rotten_flesh").unwrap();
    flesh.consume(&mut data, &mut living, 0.8);
    assert!(!living.has(Effect::Hunger));
    flesh.consume(&mut data, &mut living, 0.79);
    assert_eq!(living.effects.level(Effect::Hunger), 1);
    food("milk_bucket")
        .unwrap()
        .consume(&mut data, &mut living, 0.0);
    assert!(!living.has(Effect::Hunger));

    food("enchanted_golden_apple")
        .unwrap()
        .consume(&mut data, &mut living, 0.0);
    assert_eq!(living.absorption, 16.0);
    let full = FoodData::default();
    assert!(food("golden_apple").unwrap().edible(&full, false));
    assert!(!food("bread").unwrap().edible(&full, false));
    assert!(food("stone").is_none());
    // The table is searched by name, so every row must be in order.
    for name in [
        "apple",
        "cake",
        "dried_kelp",
        "glow_berries",
        "sweet_berries",
        "tropical_fish",
    ] {
        assert!(food(name).is_some(), "{name}");
    }
}
