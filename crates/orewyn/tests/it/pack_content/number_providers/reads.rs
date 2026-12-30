//! The providers that read command storage and environment attributes, with the values that
//! the Java server 26.4.1 gives for `compute`.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::loot::{
    AskedEnvironment, AskedOrigin, AskedReads, NumberBook, StoredNumber,
};

use super::{asked, book};

/// The tag at each path of the stored compound, and what `integer` and `float` give.
const STORED: &[(&str, Option<StoredNumber>, i32, f32)] = &[
    ("b", Some(StoredNumber::Whole(7)), 7, 7.0),
    (
        "i",
        Some(StoredNumber::Whole(16_777_217)),
        16_777_217,
        16_777_216.0,
    ),
    // A long wraps in an int.
    (
        "l",
        Some(StoredNumber::Whole(4_294_967_301)),
        5,
        4_294_967_300.0,
    ),
    ("f", Some(StoredNumber::Single(-2.7)), -2, -2.7),
    ("big", Some(StoredNumber::Double(1.0e20)), i32::MAX, 1.0e20),
    ("none", None, -9, -9.0),
];

#[test]
fn a_stored_number_is_read_as_java_casts_it() {
    let (_dir, book) = book();
    for &(path, tag, int, float) in STORED {
        let provider =
            format!(r#"{{"type":"storage","storage":"t:s","path":"{path}","fallback":-9}}"#);
        let storage = move |id: &str, _: &_| tag.filter(|_| id == "t:s");
        let reads = AskedReads {
            holder: None,
            score: &|_, _| None,
            storage: &storage,
            environment: AskedEnvironment::default(),
        };
        assert_eq!(book.int(asked(&provider), reads), Ok(int), "{path}");
        let got = book.float(asked(&provider), reads).map(f32::to_bits);
        assert_eq!(got, Ok(float.to_bits()), "{path}");
    }
}

/// The value of an attribute in a world, at a place with `biome` if it names one.
fn attribute(name: &str, environment: AskedEnvironment<'_>) -> Result<f32, String> {
    let (_dir, book) = book();
    let provider = format!(r#"{{"type":"environment_attribute","attribute":"minecraft:{name}"}}"#);
    let reads = AskedReads {
        holder: None,
        score: &|_, _| None,
        storage: &|_, _| None,
        environment,
    };
    book.float(asked(&provider), reads)
}

/// A place where every cell has the biome that `cell_biome` gives.
fn in_biome(cell_biome: &dyn Fn(BlockPos) -> Option<String>) -> AskedOrigin<'_> {
    AskedOrigin {
        block: [0, 64, 0].into(),
        cell_biome,
        world_seed: 1,
    }
}

fn overworld(time: u64) -> AskedEnvironment<'static> {
    AskedEnvironment {
        dimension: "minecraft:overworld",
        time,
        at: Some(in_biome(&|_| Some("minecraft:plains".into()))),
        ..AskedEnvironment::default()
    }
}

/// `time`, the attribute and its value.
const BY_TIME: &[(u64, &str, f32)] = &[
    (0, "visual/sun_angle", 282.374_33),
    (0, "visual/moon_angle", 462.374_33),
    (0, "visual/star_brightness", 0.054_628_745),
    (0, "visual/sky_light_factor", 0.703_315_5),
    (0, "gameplay/sky_light_level", 14.188_575),
    (0, "gameplay/cat_waking_up_gift_chance", 0.7),
    (730, "gameplay/cat_waking_up_gift_chance", 0.0),
    (6000, "visual/sun_angle", 0.0),
    (6000, "visual/moon_angle", 180.0),
    (11_800, "visual/sun_angle", 74.530_045),
    (13_000, "visual/star_brightness", 0.389_426_83),
    (13_000, "gameplay/sky_light_level", 8.087_632),
    (21_500, "gameplay/turtle_egg_hatch_chance", 1.0),
    (22_500, "gameplay/sky_light_level", 5.037_160_4),
    (23_700, "visual/sky_light_factor", 0.581_390_4),
    (100_000, "gameplay/surface_slime_spawn_chance", 0.0),
    (130_000, "gameplay/surface_slime_spawn_chance", 0.125),
    (130_000, "visual/sun_angle", 48.086_945),
];

#[test]
fn a_timeline_moves_an_attribute_with_the_clock() {
    for &(time, name, want) in BY_TIME {
        let got = attribute(name, overworld(time)).map(f32::to_bits);
        assert_eq!(got, Ok(want.to_bits()), "{name} at {time}");
    }
}

#[test]
fn rain_and_thunder_change_the_light() {
    for (thunder, name, want) in [
        (0.0, "gameplay/sky_light_level", 11.5625),
        (0.0, "visual/sky_light_factor", 0.7625),
        (1.0, "gameplay/sky_light_level", 9.199_219),
        (1.0, "visual/sky_light_factor", 0.599_218_7),
        (1.0, "visual/star_brightness", 0.0),
    ] {
        let world = AskedEnvironment {
            rain: 1.0,
            thunder,
            ..overworld(6000)
        };
        let got = attribute(name, world).map(f32::to_bits);
        assert_eq!(got, Ok(f32::to_bits(want)), "{name}, thunder {thunder}");
    }
}

#[test]
fn a_dimension_type_a_biome_and_a_place_change_an_attribute() {
    let nether = |name| {
        let world = AskedEnvironment {
            dimension: "minecraft:the_nether",
            at: Some(in_biome(&|_| None)),
            ..AskedEnvironment::default()
        };
        attribute(name, world)
    };
    assert_eq!(nether("visual/fog_start_distance"), Ok(10.0));
    assert_eq!(nether("visual/fog_end_distance"), Ok(96.0));
    assert_eq!(nether("gameplay/sky_light_level"), Ok(4.0));
    let fog = "visual/water_fog_end_distance";
    let swamp = AskedEnvironment {
        at: Some(in_biome(&|_| Some("minecraft:swamp".into()))),
        ..overworld(6000)
    };
    assert_eq!(attribute(fog, swamp), Ok(96.0 * 0.85));
    // With no place, a positional attribute has its default, also in the Nether.
    let nowhere = AskedEnvironment { at: None, ..swamp };
    assert_eq!(attribute(fog, nowhere), Ok(96.0));
    for name in ["visual/fog_color", "gameplay/none"] {
        assert!(attribute(name, overworld(0)).is_err(), "{name}");
    }
}

#[test]
fn no_attribute_is_a_whole_number() {
    let (_dir, book) = book();
    let provider = r#"{"type":"environment_attribute","attribute":"gameplay/sky_light_level"}"#;
    let reads = AskedReads {
        holder: None,
        score: &|_, _| None,
        storage: &|_, _| None,
        environment: overworld(6000),
    };
    let got = book.int(asked(provider), reads).unwrap_err();
    assert!(got.contains("cannot be converted"), "{got}");
}
