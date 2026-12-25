//! The wearers of the body and saddle items are those of the vanilla data.

#![allow(clippy::unwrap_used, reason = "a test")]

use std::path::PathBuf;

use serde_json::Value;

use super::{SADDLED, Wearer, slot, takes, wearers};
use crate::model::EquipmentSlot;

fn read(path: &str) -> Value {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla/26.4.1");
    serde_json::from_str(&std::fs::read_to_string(PathBuf::from(data).join(path)).unwrap()).unwrap()
}

/// The names of `allowed_entities`: one, a list or a tag.
fn names(allowed: &Value) -> Vec<String> {
    let bare = |v: &Value| v.as_str().unwrap().replace("minecraft:", "");
    match allowed.as_str().and_then(|s| s.strip_prefix('#')) {
        Some(tag) => {
            let tag = tag.replace("minecraft:", "");
            let file = read(&format!("data/minecraft/tags/entity_type/{tag}.json"));
            file["values"]
                .as_array()
                .unwrap()
                .iter()
                .map(bare)
                .collect()
        }
        None => match allowed.as_array() {
            Some(list) => list.iter().map(bare).collect(),
            None => vec![bare(allowed)],
        },
    }
}

#[test]
fn each_item_of_a_body_or_saddle_has_the_wearers_of_vanilla() {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla/26.4.1");
    for file in std::fs::read_dir(PathBuf::from(data).join("reports/items")).unwrap() {
        let name = file
            .unwrap()
            .path()
            .file_stem()
            .unwrap()
            .to_str()
            .unwrap()
            .to_owned();
        let item = read(&format!("reports/items/{name}.json"));
        let equip = &item["components"]["minecraft:equippable"];
        let expected = match equip["slot"].as_str() {
            Some("saddle") => Some(EquipmentSlot::Saddle),
            Some("body") => Some(EquipmentSlot::Body),
            _ => None,
        };
        assert_eq!(slot(&format!("minecraft:{name}")), expected, "{name}");
        if let Some(expected) = expected {
            let mut vanilla = names(&equip["allowed_entities"]);
            let mut ours: Vec<String> = if expected == EquipmentSlot::Saddle {
                SADDLED.iter().map(ToString::to_string).collect()
            } else {
                wearers(&name).iter().map(ToString::to_string).collect()
            };
            vanilla.sort_unstable();
            ours.sort_unstable();
            assert_eq!(ours, vanilla, "{name}");
        }
    }
}

/// The mobs of `canUseSlot` and `canDispenserEquipIntoSlot`.
#[test]
fn a_mob_takes_from_a_dispenser_as_in_vanilla() {
    let mob = |kind, baby, tame| Wearer {
        kind,
        baby,
        tame,
        picks_up: false,
    };
    let saddle = |m| takes(m, EquipmentSlot::Saddle, "saddle");
    assert!(saddle(mob("pig", false, false)));
    assert!(!saddle(mob("pig", true, false)));
    assert!(!saddle(mob("strider", true, false)));
    // A young horse takes one, a young donkey does not.
    assert!(saddle(mob("horse", true, true)));
    assert!(!saddle(mob("donkey", true, true)));
    assert!(!saddle(mob("horse", false, false)));
    assert!(!saddle(mob("cow", false, true)));
    assert!(saddle(mob("camel", false, true)));
    assert!(!saddle(mob("nautilus", false, false)));
    let body = |m, item| takes(m, EquipmentSlot::Body, item);
    assert!(!body(mob("happy_ghast", true, false), "white_harness"));
    assert!(body(
        mob("zombie_nautilus", false, true),
        "iron_nautilus_armor"
    ));
    assert!(!body(
        mob("skeleton_horse", false, true),
        "iron_horse_armor"
    ));
    assert!(!body(mob("wolf", false, true), "wolf_armor"));
}
