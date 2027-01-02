//! Who may start eating a food.

use orewyn_kernel::combat::{FoodData, food};

#[test]
fn a_full_player_eats_only_what_is_always_edible() {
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
