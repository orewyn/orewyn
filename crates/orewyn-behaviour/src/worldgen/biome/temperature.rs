//! The temperature of a biome and the snow and ice questions built on it.

use crate::vanilla::worldgen::math::java;
use std::sync::OnceLock;

use serde_json::Value;

use crate::vanilla::worldgen::data::{DataError, WorldgenData};
use crate::vanilla::worldgen::noise::{Noise, NoiseStack, SimplexNoise};
use crate::vanilla::worldgen::random::LegacyRandom;

/// The noise that varies temperature with height.
fn temperature_noise() -> &'static SimplexNoise {
    static NOISE: OnceLock<SimplexNoise> = OnceLock::new();
    NOISE.get_or_init(|| SimplexNoise::new(&mut LegacyRandom::new(1234), true))
}

/// The noise of the frozen temperature modifier.
fn frozen_temperature_noise() -> &'static NoiseStack {
    static NOISE: OnceLock<NoiseStack> = OnceLock::new();
    NOISE.get_or_init(|| {
        let mut random = LegacyRandom::new(3456);
        let first = SimplexNoise::new(&mut random, true);
        let second = SimplexNoise::new(&mut random, true);
        let third = SimplexNoise::new(&mut random, true);
        NoiseStack::builder()
            .add(first, 1.0, 0.142_857_15)
            .add(second, 0.5, 0.285_714_3)
            .add(third, 0.25, 0.571_428_6)
            .build()
    })
}

/// The noise of biome colours and placement.
pub(crate) fn biome_info_noise() -> &'static SimplexNoise {
    static NOISE: OnceLock<SimplexNoise> = OnceLock::new();
    NOISE.get_or_init(|| SimplexNoise::new(&mut LegacyRandom::new(2345), true))
}

/// The climate settings of a biome that its temperature depends on.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize, serde::Serialize)]
pub struct BiomeTemperature {
    base: f32,
    frozen: bool,
}

impl BiomeTemperature {
    /// A biome with this base temperature; `frozen` for `temperature_modifier: frozen`.
    #[must_use]
    pub fn new(base: f32, frozen: bool) -> Self {
        Self { base, frozen }
    }

    /// The temperature before the height and the modifier.
    #[must_use]
    pub fn base(self) -> f32 {
        self.base
    }

    /// Whether the temperature modifier is `frozen`.
    #[must_use]
    pub fn frozen(self) -> bool {
        self.frozen
    }

    /// Reads the temperature and its modifier from a biome JSON.
    ///
    /// # Errors
    /// When `temperature` is missing.
    pub fn from_json(json: &Value) -> Result<Self, DataError> {
        let base = json
            .get("temperature")
            .and_then(Value::as_f64)
            .ok_or_else(|| DataError::invalid("biome: missing temperature"))?;
        let frozen = json.get("temperature_modifier").and_then(Value::as_str) == Some("frozen");
        Ok(Self::new(java::d2f(base), frozen))
    }

    /// The temperature of the biome `id`.
    ///
    /// # Errors
    /// When the biome file is missing or has no temperature.
    pub fn load(data: &WorldgenData, id: &str) -> Result<Self, DataError> {
        Self::from_json(&*data.read("biome", id)?)
    }

    fn modified(self, x: i32, z: i32) -> f32 {
        if !self.frozen {
            return self.base;
        }
        let large = f64::from(
            frozen_temperature_noise().get2(f64::from(x) * 0.05, f64::from(z) * 0.05) * 7.0_f32,
        );
        let edge = f64::from(biome_info_noise().get2(f64::from(x) * 0.2, f64::from(z) * 0.2));
        if large + edge < 0.3 {
            let small =
                f64::from(biome_info_noise().get2(f64::from(x) * 0.09, f64::from(z) * 0.09));
            if small < 0.8 {
                return 0.2;
            }
        }
        self.base
    }

    /// The temperature at a block, cooler above the snow line.
    #[must_use]
    pub fn at(self, x: i32, y: i32, z: i32, sea_level: i32) -> f32 {
        let adjusted = self.modified(x, z);
        let snow_level = sea_level + 17;
        if y > snow_level {
            let v = temperature_noise().get2(
                f64::from(java::i2f(x) / 8.0_f32),
                f64::from(java::i2f(z) / 8.0_f32),
            ) * 8.0_f32;
            adjusted - (v + java::i2f(y) - java::i2f(snow_level)) * 0.05_f32 / 40.0_f32
        } else {
            adjusted
        }
    }

    /// Whether it is cold enough at the position for snow.
    #[must_use]
    #[allow(
        clippy::neg_cmp_op_on_partial_ord,
        reason = "`!(t >= 0.15)` is true for NaN, as in Java"
    )]
    pub fn cold_enough_to_snow(self, x: i32, y: i32, z: i32, sea_level: i32) -> bool {
        !(self.at(x, y, z, sea_level) >= 0.15_f32)
    }
}
