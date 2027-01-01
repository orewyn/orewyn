//! What food does to effects, and who may start eating it.

use orewyn_kernel::combat::{Effect, FoodData, Living, food};

use super::hurt;

fn eat(name: &str, living: &mut Living, roll: f32) {
    for change in food(name).unwrap().effect_changes(living, roll) {
        living.change_effects(change);
    }
}

#[test]
fn foods_give_and_take_effects() {
    let mut living = hurt(20.0);
    eat("rotten_flesh", &mut living, 0.8);
    assert!(!living.has(Effect::Hunger));
    eat("rotten_flesh", &mut living, 0.79);
    assert_eq!(living.effects.level(Effect::Hunger), 1);
    eat("milk_bucket", &mut living, 0.0);
    assert!(!living.has(Effect::Hunger));
    eat("enchanted_golden_apple", &mut living, 0.0);
    assert_eq!(living.absorption, 16.0);
    let full = FoodData::default();
    assert!(food("golden_apple").unwrap().edible(&full, false));
    assert!(!food("bread").unwrap().edible(&full, false));
    assert!(food("stone").is_none());
    // The table is searched by name, so every row must be in order.
    for name in [
        "apple",
        "dried_kelp",
        "glow_berries",
        "sweet_berries",
        "tropical_fish",
    ] {
        assert!(food(name).is_some(), "{name}");
    }
}
