//! Every dispense behaviour of the vanilla data is built or listed here as pending.

#![allow(clippy::unwrap_used, reason = "a test")]

use std::collections::BTreeSet;
use std::path::PathBuf;

use super::behaviour;

/// The behaviours of `data/minecraft/dispense_behavior` that are built. `filled_bucket` pours
/// water, lava and powder snow; fish buckets are thrown out. `shears` cuts a full hive only.
const BUILT: [&str; 19] = [
    "armor_stand",
    "bone_meal",
    "default",
    "default_projectile",
    "empty_bucket",
    "equipment",
    "filled_bucket",
    "firework_rocket",
    "flint_and_steel",
    "glass_bottle",
    "glowstone",
    "honeycomb",
    "potion",
    "shears",
    "shulker_box",
    "spawn_egg",
    "thrown_potion",
    "tnt",
    "wind_charge",
];

/// Those whose items are thrown out until they are built
/// (<https://github.com/orewyn/orewyn/issues/680>). `dropper` is the dropper's own.
const PENDING: [&str; 8] = [
    "boat",
    "brush",
    "carved_pumpkin",
    "chest",
    "dropper",
    "fire_charge",
    "minecart",
    "wither_skeleton_skull",
];

fn data(path: &str) -> PathBuf {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla/26.4.1");
    PathBuf::from(data).join(path)
}

#[test]
fn every_vanilla_behaviour_is_built_or_pending() {
    let vanilla: BTreeSet<String> = std::fs::read_dir(data("data/minecraft/dispense_behavior"))
        .unwrap()
        .filter_map(|f| Some(f.unwrap().path().file_stem()?.to_str()?.to_owned()))
        .collect();
    let listed: BTreeSet<String> = BUILT.iter().chain(&PENDING).map(|&n| n.into()).collect();
    assert_eq!(vanilla, listed);
}

#[test]
fn each_item_of_a_built_behaviour_has_it() {
    for file in std::fs::read_dir(data("reports/items")).unwrap() {
        let path = file.unwrap().path();
        let item = format!("minecraft:{}", path.file_stem().unwrap().to_str().unwrap());
        let doc: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let vanilla = doc["components"]["minecraft:dispense_behavior"]
            .as_str()
            .and_then(|b| b.strip_prefix("minecraft:"))
            .unwrap_or("default");
        // Fish buckets are still thrown out, and so is the bottle o' enchanting, which has
        // vanilla's behaviour of a potion but no projectile yet.
        let poured = [
            "minecraft:water_bucket",
            "minecraft:lava_bucket",
            "minecraft:powder_snow_bucket",
        ];
        let expected = (BUILT.contains(&vanilla) && vanilla != "default")
            && item != "minecraft:experience_bottle"
            && (vanilla != "filled_bucket" || poured.contains(&item.as_str()));
        let found = behaviour::of(&item).map(|b| format!("{b:?}").to_lowercase());
        let expected = expected.then(|| vanilla.replace('_', ""));
        assert_eq!(found, expected, "{item}");
    }
}
