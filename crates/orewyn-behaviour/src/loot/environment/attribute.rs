//! The environment attributes that a number provider can read: those of a float. Vanilla
//! 26.4.1 has none of an int.

/// One attribute, as `EnvironmentAttributes` declares it.
#[derive(Debug)]
pub(crate) struct Attribute {
    /// Its ID without `minecraft:`.
    pub(crate) name: &'static str,
    pub(crate) default: f32,
    /// Whether biomes change it, so that it has a value at a place only.
    pub(crate) positional: bool,
    /// What a value is kept within.
    pub(crate) range: (f32, f32),
}

const ANY: (f32, f32) = (f32::NEG_INFINITY, f32::INFINITY);
const DISTANCE: (f32, f32) = (0.0, f32::INFINITY);
const UNIT: (f32, f32) = (0.0, 1.0);

const fn at(name: &'static str, default: f32, range: (f32, f32)) -> Attribute {
    Attribute {
        name,
        default,
        positional: true,
        range,
    }
}

pub(crate) static ATTRIBUTES: [Attribute; 18] = [
    at("visual/fog_start_distance", 0.0, ANY),
    at("visual/fog_end_distance", 1024.0, DISTANCE),
    at("visual/sky_fog_end_distance", 512.0, DISTANCE),
    at("visual/cloud_fog_end_distance", 2048.0, DISTANCE),
    at("visual/water_fog_start_distance", -8.0, ANY),
    at("visual/water_fog_end_distance", 96.0, DISTANCE),
    at("visual/cloud_height", 192.33, ANY),
    at("visual/sun_angle", 0.0, ANY),
    at("visual/moon_angle", 0.0, ANY),
    at("visual/star_angle", 0.0, ANY),
    at("visual/star_brightness", 0.0, UNIT),
    at("visual/sky_light_factor", 1.0, UNIT),
    at("audio/music_volume", 1.0, UNIT),
    Attribute {
        name: "gameplay/sky_light_level",
        default: 15.0,
        positional: false,
        range: (0.0, 15.0),
    },
    at("gameplay/turtle_egg_hatch_chance", 0.002, UNIT),
    at("gameplay/surface_slime_spawn_chance", 0.0, UNIT),
    at("gameplay/cat_waking_up_gift_chance", 0.0, UNIT),
    at(
        "gameplay/creature_world_gen_spawn_probability",
        0.1,
        (0.0, 0.999_999_9),
    ),
];

/// The attribute of a float with this full ID.
pub(crate) fn of(id: &str) -> Option<&'static Attribute> {
    let name = id.strip_prefix("minecraft:")?;
    ATTRIBUTES.iter().find(|a| a.name == name)
}
