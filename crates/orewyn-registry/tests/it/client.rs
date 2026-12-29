//! What the client of vanilla 26.4.1 refuses to decode is refused.

use orewyn_registry::load;
use serde_json::{Value, json};

use crate::refused::{OneEach, candidate, enchantment, whys};

/// Each of these the client of vanilla 26.4.1 refuses to decode.
#[test]
fn what_the_client_refuses_in_an_effect_is_refused() {
    let effect = |effect: Value| json!({"minecraft:tick": [{"effect": effect}]});
    let ignite = |duration: Value| effect(json!({"type": "ignite", "duration": duration}));
    let play = |sound: Value, volume: Value| {
        effect(json!({"type": "play_sound", "sound": sound, "volume": volume, "pitch": 1}))
    };
    let near = |offset: i32| {
        effect(
            json!({"type": "replace_block", "block_state": {"id": "real"},
            "predicate": {"type": "inside_world_bounds", "offset": [0, offset, 0]}}),
        )
    };
    let explode = |particle: Value| {
        effect(
            json!({"type": "explode", "radius": 1, "block_interaction": "none",
            "block_particles": [particle]}),
        )
    };
    let requires = |predicate: Value| {
        json!({"minecraft:tick": [{"effect": {"type": "ignite", "duration": 1},
            "requirements": {"type": "entity_properties", "entity": "this",
                "predicate": predicate}}]})
    };
    let flame = json!({"type": "real"});
    let bad = [
        ignite(json!({"type": "constant", "value": 1})),
        ignite(json!({"type": "clamped", "value": 1, "min": 1.0, "max": 1.000_000_000_01})),
        ignite(json!(1e300)),
        play(
            json!("real"),
            json!({"type": "uniform", "min_inclusive": 1, "max_exclusive": 1}),
        ),
        play(json!(vec!["real"; 256]), json!(1)),
        near(17),
        explode(json!({"data": {"data": flame, "scaling": 1}, "weight": 1})),
        explode(json!({"particle": flame, "weight": 3_000_000_000_u32})),
        requires(json!({"flags": {}, "minecraft:flags": {}})),
        requires(json!({"type_specific/player": {"level": {"max": 3_000_000_000_u32}}})),
    ];
    let good = [
        near(-16),
        explode(json!({"particle": flame, "weight": 1})),
        play(
            json!("real"),
            json!({"type": "uniform", "min_inclusive": 1, "max_exclusive": 2}),
        ),
    ];
    for (n, value) in bad.into_iter().enumerate() {
        let entry = enchantment("effects", value);
        let added = load(vec![candidate("enchantment", "t:a", entry)], &OneEach);
        assert!(added.entries.is_empty(), "bad {n}");
    }
    for value in good {
        let entry = enchantment("effects", value);
        let added = load(vec![candidate("enchantment", "t:a", entry)], &OneEach);
        assert_eq!(added.entries.len(), 1, "{:?}", whys(&added));
    }
}

#[test]
fn what_the_client_refuses_elsewhere_is_refused() {
    let painting =
        |title: Value| json!({"width": 1, "height": 1, "asset_id": "t:a", "title": title});
    let biome = |attributes: Value| {
        json!({"has_precipitation": true, "temperature": 0.5, "downfall": 0.5,
            "effects": {"water_color": "#3f76e4"}, "attributes": attributes})
    };
    let instrument = |range: f64| json!({"sound_event": "real", "use_duration": 1, "range": range, "description": "a"});
    let dust = json!({"type": "real", "color": "#ff0000", "scale": 1});
    let bad = [
        (
            "painting_variant",
            painting(json!({"type": "keybind", "text": "a"})),
        ),
        (
            "painting_variant",
            painting(json!({"type": "text", "translate": "a"})),
        ),
        ("instrument", instrument(1e300)),
        ("instrument", instrument(1e-300)),
        (
            "worldgen/biome",
            biome(json!({"visual/sky_color": 1, "minecraft:visual/sky_color": 2})),
        ),
        (
            "worldgen/biome",
            biome(json!({"visual/default_dripstone_particle": dust})),
        ),
    ];
    for (registry, entry) in bad {
        let added = load(vec![candidate(registry, "t:a", entry.clone())], &OneEach);
        assert!(added.entries.is_empty(), "{entry}");
    }
}
