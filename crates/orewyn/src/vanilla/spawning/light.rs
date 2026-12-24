//! The light that monsters need, by dimension type, and the chance of a surface slime by
//! the phase of the moon.

use std::collections::BTreeMap;
use std::path::Path;

use orewyn_shared::world::spawning::SpawnView;

use super::biomes::provider;
use super::data::{read, wrong};
use super::error::SpawnDataError;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// A whole number, drawn evenly between two.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Provider {
    low: u32,
    high: u32,
}

impl Provider {
    pub(super) fn new(low: u32, high: u32) -> Self {
        Self {
            low,
            high: high.max(low),
        }
    }

    pub(super) fn bounds(self) -> (u32, u32) {
        (self.low, self.high)
    }
}

/// The light level `raw` as the eye of a mob weighs it, from 0 to 1.
pub(super) fn magic_light(raw: u8, ambient: f32) -> f32 {
    let v = f32::from(raw) / 15.0;
    let curved = v / (4.0 - 3.0 * v);
    curved + ambient * (1.0 - curved)
}

/// Draws from `low` to `high`; no draw when they are the same.
pub(super) fn sample((low, high): (u32, u32), random: &mut LegacyRandom) -> u32 {
    if high <= low {
        return low;
    }
    let span = i32::try_from(high - low + 1).unwrap_or(i32::MAX);
    low + random.next_int_bounded(span).unsigned_abs()
}

/// What a dimension type says about monsters and light.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Dimension {
    pub block_limit: u8,
    pub light_test: (u32, u32),
    pub ambient: f32,
    pub sea_level: i32,
    pub ceiling: bool,
}

#[derive(Debug, Default)]
pub(super) struct Light {
    dimensions: BTreeMap<String, Dimension>,
    /// The chance of a slime on the surface, by moon phase.
    slime_chance: Vec<f32>,
}

/// Ticks in a day: the moon changes its phase once a day.
const DAY: u64 = 24_000;

impl Light {
    pub(super) fn load(minecraft: &Path) -> Result<Self, SpawnDataError> {
        let mut dimensions = BTreeMap::new();
        // `ponytail:` the sea level of vanilla's noise settings by dimension type, so a flat
        // world has that of the overworld. Upgrade path: the generator says it.
        for (name, sea_level) in [
            ("overworld", 63),
            ("overworld_caves", 63),
            ("the_nether", 32),
            ("the_end", 0),
        ] {
            let path = minecraft
                .join("dimension_type")
                .join(format!("{name}.json"));
            let json = read(&path)?;
            let limit = json["monster_spawn_block_light_limit"].as_u64();
            let ambient = json["ambient_light"].as_f64();
            let (Some(limit), Some(ambient)) = (limit, ambient) else {
                return Err(wrong(&path, "no light numbers"));
            };
            let light_test = provider(&path, &json["monster_spawn_light_level"])?;
            let dimension = Dimension {
                block_limit: u8::try_from(limit).unwrap_or(15),
                light_test: light_test.bounds(),
                ambient: crate::vanilla::worldgen::math::java::d2f(ambient),
                sea_level,
                ceiling: json["has_ceiling"].as_bool().unwrap_or(false),
            };
            dimensions.insert(format!("minecraft:{name}"), dimension);
        }
        let path = minecraft.join("timeline/moon.json");
        let json = read(&path)?;
        let frames = &json["tracks"]["minecraft:gameplay/surface_slime_spawn_chance"]["keyframes"];
        let slime_chance = frames
            .as_array()
            .ok_or_else(|| wrong(&path, "no slime chance keyframes"))?
            .iter()
            .map(|f| {
                let value = f["value"].as_f64().unwrap_or_default();
                crate::vanilla::worldgen::math::java::d2f(value)
            })
            .collect();
        Ok(Self {
            dimensions,
            slime_chance,
        })
    }

    /// The dimension type of a world; that of the overworld for one of a datapack.
    pub(super) fn dimension(&self, view: &dyn SpawnView) -> Dimension {
        let by_name = |n: &str| self.dimensions.get(n).copied();
        by_name(view.dimension_type())
            .or_else(|| by_name("minecraft:overworld"))
            .unwrap_or_default()
    }

    pub(super) fn slime_chance(&self, day_time: u64) -> f32 {
        let phases = u64::try_from(self.slime_chance.len()).unwrap_or(0).max(1);
        let phase = usize::try_from((day_time / DAY) % phases).unwrap_or(0);
        self.slime_chance.get(phase).copied().unwrap_or(0.0)
    }
}
