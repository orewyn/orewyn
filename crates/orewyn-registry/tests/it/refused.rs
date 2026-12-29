//! An entry that the client could not read, or that names something that does not exist, is
//! left out, for each registry.

use orewyn_registry::{Added, Candidate, Known, REGISTRIES, load};
use serde_json::{Value, json};

/// A registry data that has the entry `minecraft:real` and the tag `minecraft:real` only.
pub(crate) struct OneEach;

impl Known for OneEach {
    fn entry(&self, _: &str, id: &str) -> bool {
        id == "minecraft:real"
    }

    fn tag(&self, _: &str, tag: &str) -> bool {
        tag == "minecraft:real"
    }

    fn property(&self, _: &str, name: &str, value: &str) -> bool {
        (name, value) == ("age", "0")
    }
}

pub(crate) fn candidate(registry: &str, id: &str, json: Value) -> Candidate {
    Candidate {
        registry: registry.to_owned(),
        id: id.to_owned(),
        json: Ok(json),
    }
}

/// A good entry of each registry, and a change that the client cannot read or that names what
/// is not there.
pub(crate) fn entries() -> Vec<(&'static str, Value, &'static str, Value)> {
    let text = json!({"translate": "a.b"});
    vec![
        (
            "banner_pattern",
            json!({"asset_id": "t:a", "translation_key": "a"}),
            "asset_id",
            json!(1),
        ),
        (
            "damage_type",
            json!({"message_id": "a", "scaling": "always", "exhaustion": 0.1}),
            "scaling",
            json!("sometimes"),
        ),
        (
            "enchantment",
            json!({"description": text, "supported_items": "#real", "weight": 1, "max_level": 1,
                "min_cost": {"base": 1, "per_level_above_first": 0},
                "max_cost": {"base": 2, "per_level_above_first": 0},
                "anvil_cost": 1, "slots": ["any"]}),
            "supported_items",
            json!("minecraft:imaginary"),
        ),
        (
            "instrument",
            json!({"sound_event": "real", "use_duration": 1.0, "range": 1.0, "description": text}),
            "sound_event",
            json!("minecraft:imaginary"),
        ),
        (
            "jukebox_song",
            json!({"sound_event": {"sound_id": "t:song"}, "length_in_seconds": 1.0,
                "comparator_output": 1, "description": text}),
            "comparator_output",
            json!(16),
        ),
        (
            "painting_variant",
            json!({"width": 1, "height": 1, "asset_id": "t:a"}),
            "width",
            json!(17),
        ),
        (
            "trim_material",
            json!({"palette_id": "t:a", "description": text}),
            "description",
            json!(1),
        ),
        (
            "trim_pattern",
            json!({"asset_id": "t:a", "description": text}),
            "asset_id",
            json!("A A"),
        ),
        (
            "worldgen/biome",
            json!({"has_precipitation": true, "temperature": 0.5, "downfall": 0.5,
                "effects": {"water_color": "#3f76e4"}}),
            "effects",
            json!({"water_color": "blue"}),
        ),
    ]
}

pub(crate) fn whys(added: &Added) -> Vec<(&str, &str)> {
    let refused = added.refused.iter();
    refused.map(|r| (r.id.as_str(), r.why.as_str())).collect()
}

#[test]
fn a_bad_entry_of_each_registry_is_left_out() {
    let entries = entries();
    assert_eq!(entries.len(), REGISTRIES.len());
    for (registry, good, key, bad) in entries {
        let mut broken = good.clone();
        broken[key] = bad;
        let added = load(
            vec![
                candidate(registry, "t:good", good.clone()),
                candidate(registry, "t:bad", broken),
                candidate(registry, "minecraft:real", good),
            ],
            &OneEach,
        );
        let kept: Vec<_> = added.entries[registry].iter().map(|(id, _)| id).collect();
        assert_eq!(kept, ["t:good"], "{registry}: {:?}", whys(&added));
        let refused: Vec<_> = whys(&added).iter().map(|(id, _)| *id).collect();
        assert!(refused.contains(&"t:bad"), "{registry}: {refused:?}");
        assert!(
            refused.contains(&"minecraft:real"),
            "{registry}: {refused:?}"
        );
    }
}

/// An enchantment with the effects `effects`, or that shuts out `exclusive`.
pub(crate) fn enchantment(key: &str, value: Value) -> Value {
    let mut entry = entries().remove(2).1;
    entry[key] = value;
    entry
}

#[test]
fn an_entry_that_names_a_refused_one_is_refused() {
    let shuts_out = |other: &str| enchantment("exclusive_set", json!(other));
    let added = load(
        vec![
            candidate("enchantment", "t:a", shuts_out("t:b")),
            candidate("enchantment", "t:b", shuts_out("t:gone")),
            candidate("enchantment", "t:c", shuts_out("t:c")),
        ],
        &OneEach,
    );
    let kept: Vec<_> = added.entries["enchantment"]
        .iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(kept, ["t:c"], "{:?}", whys(&added));
}

#[test]
fn what_an_effect_does_is_checked() {
    let value = json!({"type": "minecraft:add", "value": {"type": "linear", "base": 1.0,
        "per_level_above_first": 1.0}});
    let effect = |condition: Value| json!({"minecraft:damage": [{"effect": value, "requirements": condition}]});
    let good = effect(json!({"type": "weather_check", "thundering": true}));
    // A damage effect has no tool to look at, and the key is not one of the codec.
    let tool = effect(json!({"type": "match_tool"}));
    let unknown = effect(json!({"type": "weather_check", "snowing": true}));
    let other = json!({"minecraft:no_such_component": []});
    let added = load(
        vec![
            candidate("enchantment", "t:good", enchantment("effects", good)),
            candidate("enchantment", "t:tool", enchantment("effects", tool)),
            candidate("enchantment", "t:key", enchantment("effects", unknown)),
            candidate("enchantment", "t:other", enchantment("effects", other)),
        ],
        &OneEach,
    );
    assert_eq!(added.entries["enchantment"].len(), 1, "{:?}", whys(&added));
    assert_eq!(added.refused.len(), 3);
}

#[test]
fn a_biome_is_sent_without_what_only_the_server_reads() {
    let biome = json!({"has_precipitation": true, "temperature": 0.5, "downfall": 0.5,
        "effects": {"water_color": "#3f76e4"}, "features": [["t:none"]],
        "attributes": {"minecraft:visual/sky_color": "#000000",
            "minecraft:gameplay/monsters_burn": false}});
    let added = load(vec![candidate("worldgen/biome", "t:a", biome)], &OneEach);
    let sent = format!("{:?}", added.entries["worldgen/biome"]);
    assert!(sent.contains("sky_color"), "{sent}");
    assert!(
        !sent.contains("features") && !sent.contains("monsters_burn"),
        "{sent}"
    );
}

#[test]
fn the_limits_hold() {
    let banner = |n: usize| {
        let json = json!({"asset_id": "t:a", "translation_key": "a"});
        candidate("banner_pattern", &format!("t:{n:04}"), json)
    };
    let added = load((0..1025).map(banner).collect(), &OneEach);
    assert_eq!(added.entries["banner_pattern"].len(), 1024);
    assert_eq!(added.refused.len(), 1);

    let long = |n: usize| {
        let json = json!({"asset_id": "t:a", "translation_key": "a".repeat(30_000)});
        candidate("banner_pattern", &format!("t:{n}"), json)
    };
    let added = load((0..40).map(long).collect(), &OneEach);
    assert_eq!(added.entries["banner_pattern"].len(), 34);
    assert!(added.refused[0].why.contains("bytes"), "{:?}", whys(&added));
}

#[test]
fn a_string_that_nbt_cannot_hold_is_refused() {
    let json = json!({"asset_id": "t:a", "translation_key": "a".repeat(40_000)});
    let added = load(vec![candidate("banner_pattern", "t:a", json)], &OneEach);
    assert!(added.entries.is_empty(), "{:?}", whys(&added));
}
