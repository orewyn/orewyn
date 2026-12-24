//! Every dispense behaviour of the vanilla data is built or listed here as pending.

#![allow(clippy::unwrap_used, reason = "a test")]

use std::collections::BTreeSet;

use super::BEHAVIOURS;

/// The behaviours of `data/minecraft/dispense_behavior` that are built. `filled_bucket` pours
/// water and lava; fish and powder snow buckets are thrown out.
const BUILT: [&str; 5] = [
    "bone_meal",
    "default",
    "empty_bucket",
    "filled_bucket",
    "flint_and_steel",
];

/// Those whose items are thrown out until they are built
/// (<https://github.com/orewyn/orewyn/issues/680>). `dropper` is the dropper's own.
const PENDING: [&str; 22] = [
    "armor_stand",
    "boat",
    "brush",
    "carved_pumpkin",
    "chest",
    "default_projectile",
    "dropper",
    "equipment",
    "fire_charge",
    "firework_rocket",
    "glass_bottle",
    "glowstone",
    "honeycomb",
    "minecart",
    "potion",
    "shears",
    "shulker_box",
    "spawn_egg",
    "thrown_potion",
    "tnt",
    "wind_charge",
    "wither_skeleton_skull",
];

#[test]
fn every_vanilla_behaviour_is_built_or_pending() {
    let dir = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/data/minecraft/dispense_behavior"
    );
    let vanilla: BTreeSet<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|f| Some(f.unwrap().path().file_stem()?.to_str()?.to_owned()))
        .collect();
    let listed: BTreeSet<String> = BUILT.iter().chain(&PENDING).map(|&n| n.into()).collect();
    assert_eq!(vanilla, listed);
    assert_eq!(BEHAVIOURS.len(), 5, "change BUILT with the table");
}
