//! The environment attributes of a world: the layers of its dimension type, of the biome, of
//! its timelines and of the weather, as vanilla's `EnvironmentAttributeSystem` stacks them
//! ([loot](../../../../docs/design/loot.md#number-providers)).

mod attribute;
mod load;
mod modifier;
mod track;

use std::collections::BTreeMap;

use orewyn_shared::world::Dimension as Extent;
use orewyn_shared::world::loot::{AskedEnvironment, AskedOrigin};

pub(crate) use attribute::{Attribute, of as attribute};
use modifier::{Entry, lerp};
use track::Track;

use crate::vanilla::worldgen::biome::{obfuscate_seed, zoomed_quart};

/// The sky light level that rain and thunder pull towards.
const WEATHER_LIGHT: f32 = 4.0;
/// The sky light factor that they pull towards.
const WEATHER_FACTOR: f32 = 0.24;
/// How hard rain and thunder pull.
const RAIN: f32 = 0.312_5;
const THUNDER: f32 = 0.527_343_75;

/// The float attributes that a file sets, by the name of the attribute.
type Entries = BTreeMap<&'static str, Entry>;

#[derive(Debug, Default)]
struct Dimension {
    attributes: Entries,
    /// The IDs of its timelines, in the order of their tag.
    timelines: Vec<String>,
}

#[derive(Debug, Default)]
struct Timeline {
    period: Option<i64>,
    tracks: BTreeMap<&'static str, Track>,
}

/// What the attributes of every world come from.
#[derive(Debug, Default)]
pub(crate) struct Environment {
    dimensions: BTreeMap<String, Dimension>,
    biomes: BTreeMap<String, Entries>,
    timelines: BTreeMap<String, Timeline>,
}

impl Environment {
    /// The value of `attribute` in the world of `asked`. One that is positional has its
    /// default where the caller says no place, as in vanilla.
    pub(crate) fn value(&self, attribute: &Attribute, asked: AskedEnvironment<'_>) -> f32 {
        if attribute.positional && asked.at.is_none() {
            return attribute.default;
        }
        let name = attribute.name;
        let mut value = attribute.default;
        let dimension = self.dimensions.get(asked.dimension);
        if let Some(entry) = dimension.and_then(|d| d.attributes.get(name)) {
            value = entry.apply(value);
        }
        let biome = asked
            .at
            .and_then(|at| self.biomes.get(&origin_biome(at, asked.dimension)?));
        if let Some(entry) = biome.and_then(|b| b.get(name))
            && attribute.positional
        {
            value = entry.apply(value);
        }
        let ids = dimension.map_or(&[][..], |d| d.timelines.as_slice());
        for timeline in ids.iter().filter_map(|id| self.timelines.get(id)) {
            if let Some(track) = timeline.tracks.get(name) {
                value = track.apply(value, asked.time, timeline.period);
            }
        }
        let (low, high) = attribute.range;
        weather(name, value, asked).clamp(low, high)
    }
}

/// The biome of the block of `origin`: that of the cell that vanilla's zoom picks.
fn origin_biome(origin: AskedOrigin<'_>, dimension: &str) -> Option<String> {
    let shape = Extent::vanilla(dimension);
    let [x, y, z] = zoomed_quart(obfuscate_seed(origin.world_seed), origin.block.into());
    let lowest = shape.min_y >> 2;
    let y = y.clamp(lowest, lowest + (shape.height >> 2) - 1);
    (origin.cell_biome)([x, y, z].map(|q| q.saturating_mul(4)).into())
}

/// Vanilla's `WeatherAttributes`, for the attributes of a float that it changes.
fn weather(name: &str, value: f32, asked: AskedEnvironment<'_>) -> f32 {
    // What it pulls towards; `None` where weather sets the value to 0.
    let towards = match name {
        "gameplay/sky_light_level" => Some(WEATHER_LIGHT),
        "visual/sky_light_factor" => Some(WEATHER_FACTOR),
        "visual/star_brightness" => None,
        _ => return value,
    };
    let under = |hard, v| towards.map_or(0.0, |to| lerp(hard, v, to));
    let thunder = asked.thunder * asked.rain;
    let rain = asked.rain - thunder;
    let mut value = value;
    if rain > 0.0 {
        value = lerp(rain, value, under(RAIN, value));
    }
    if thunder > 0.0 {
        value = lerp(thunder, value, under(THUNDER, value));
    }
    value
}
