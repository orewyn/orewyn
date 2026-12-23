//! `FloatProvider`.

use serde_json::Value;

use super::{bad, type_of};
use crate::worldgen::data::DataError;
use crate::worldgen::random::RandomSource;

/// `FloatProvider`.
#[derive(Clone, Copy, Debug)]
pub enum FloatProvider {
    /// A fixed value.
    Constant(f32),
    /// From `min` up to `max`.
    Uniform(f32, f32),
    /// `clamp(mean + gaussian * deviation, min, max)`.
    ClampedNormal {
        /// The mean.
        mean: f32,
        /// The deviation.
        deviation: f32,
        /// The lowest value.
        min: f32,
        /// The highest value.
        max: f32,
    },
    /// Two uniforms, flat over `plateau`.
    Trapezoid {
        /// The lowest value.
        min: f32,
        /// The highest value.
        max: f32,
        /// The width of the flat top.
        plateau: f32,
    },
}

/// `ClampedNormalFloat.sample`.
pub fn clamped_normal<R: RandomSource>(
    random: &mut R,
    mean: f32,
    deviation: f32,
    (min, max): (f32, f32),
) -> f32 {
    let value = mean + random.next_gaussian() as f32 * deviation;
    value.max(min).min(max)
}

impl FloatProvider {
    /// Reads a provider: a number or an object with a `type`.
    ///
    /// # Errors
    /// For an unknown type or a missing field.
    pub fn parse(v: &Value) -> Result<Self, DataError> {
        if let Some(c) = v.as_f64() {
            return Ok(Self::Constant(c as f32));
        }
        let number = |k: &str| v[k].as_f64().map(|f| f as f32).ok_or_else(|| bad(k));
        Ok(match type_of(v) {
            "constant" => Self::Constant(number("value")?),
            "uniform" => Self::Uniform(number("min_inclusive")?, number("max_exclusive")?),
            "clamped_normal" => Self::ClampedNormal {
                mean: number("mean")?,
                deviation: number("deviation")?,
                min: number("min")?,
                max: number("max")?,
            },
            "trapezoid" => Self::Trapezoid {
                min: number("min")?,
                max: number("max")?,
                plateau: number("plateau")?,
            },
            other => return Err(bad(format!("float provider {other}"))),
        })
    }

    /// `sample(random)`.
    pub fn sample<R: RandomSource>(&self, random: &mut R) -> f32 {
        match *self {
            Self::Constant(c) => c,
            Self::Uniform(min, max) => random.next_float() * (max - min) + min,
            Self::ClampedNormal {
                mean,
                deviation,
                min,
                max,
            } => clamped_normal(random, mean, deviation, (min, max)),
            Self::Trapezoid { min, max, plateau } => {
                let range = max - min;
                let start = (range - plateau) / 2.0;
                let end = range - start;
                min + random.next_float() * end + random.next_float() * start
            }
        }
    }
}
