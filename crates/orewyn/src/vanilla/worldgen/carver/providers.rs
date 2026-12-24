//! The value providers that carvers use: float, int and height providers and vertical anchors.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::state::Anchors;

fn bad(what: &str) -> DataError {
    DataError::invalid(format!("carver data: {what}"))
}

fn float_field(v: &Value, key: &str) -> Result<f32, DataError> {
    v.get(key)
        .and_then(Value::as_f64)
        .map(java::d2f)
        .ok_or_else(|| bad(key))
}

/// `FloatProvider`: constant, uniform or trapezoid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FloatProvider {
    /// A fixed value.
    Constant(f32),
    /// `Mth.randomBetween(min, max_exclusive)`.
    Uniform {
        /// The lowest value.
        min: f32,
        /// The bound, never reached.
        max: f32,
    },
    /// A trapezoid between `min` and `max` with a flat top of width `plateau`.
    Trapezoid {
        /// The lowest value.
        min: f32,
        /// The highest value.
        max: f32,
        /// The width of the flat top.
        plateau: f32,
    },
}

impl FloatProvider {
    /// Reads a provider from JSON: a number or an object with a `type`.
    ///
    /// # Errors
    /// When the shape or the type is not one a carver uses.
    pub fn parse(v: &Value) -> Result<Self, DataError> {
        if let Some(c) = v.as_f64() {
            return Ok(Self::Constant(java::d2f(c)));
        }
        let ty = v.get("type").and_then(Value::as_str).unwrap_or_default();
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "constant" => Ok(Self::Constant(float_field(v, "value")?)),
            "uniform" => Ok(Self::Uniform {
                min: float_field(v, "min_inclusive")?,
                max: float_field(v, "max_exclusive")?,
            }),
            "trapezoid" => Ok(Self::Trapezoid {
                min: float_field(v, "min")?,
                max: float_field(v, "max")?,
                plateau: float_field(v, "plateau")?,
            }),
            other => Err(bad(&format!("float provider type {other}"))),
        }
    }

    /// `sample(random)`.
    pub fn sample<R: RandomSource>(&self, random: &mut R) -> f32 {
        match *self {
            Self::Constant(c) => c,
            Self::Uniform { min, max } => random.next_float_between(min, max),
            Self::Trapezoid { min, max, plateau } => {
                let range = max - min;
                let plateau_start = (range - plateau) / 2.0;
                let plateau_end = range - plateau_start;
                min + random.next_float() * plateau_end + random.next_float() * plateau_start
            }
        }
    }
}

/// `IntProvider`: constant or very biased to the bottom (all that carvers use).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntProvider {
    /// A fixed value.
    Constant(i32),
    /// `min + nextInt(nextInt(nextInt(max - min + 1) + 1) + 1)`.
    VeryBiasedToBottom {
        /// The lowest value.
        min: i32,
        /// The highest value.
        max: i32,
    },
}

impl IntProvider {
    /// Reads a provider from JSON.
    ///
    /// # Errors
    /// When the shape or the type is not one a carver uses.
    pub fn parse(v: &Value) -> Result<Self, DataError> {
        let int = |key: &str| {
            v.get(key)
                .and_then(Value::as_i64)
                .and_then(|i| i32::try_from(i).ok())
                .ok_or_else(|| bad(key))
        };
        if let Some(c) = v.as_i64() {
            return i32::try_from(c).map(Self::Constant).map_err(|_| bad("int"));
        }
        let ty = v.get("type").and_then(Value::as_str).unwrap_or_default();
        match ty.strip_prefix("minecraft:").unwrap_or(ty) {
            "constant" => Ok(Self::Constant(int("value")?)),
            "very_biased_to_bottom" => Ok(Self::VeryBiasedToBottom {
                min: int("min_inclusive")?,
                max: int("max_inclusive")?,
            }),
            other => Err(bad(&format!("int provider type {other}"))),
        }
    }

    /// `sample(random)`.
    pub fn sample<R: RandomSource>(&self, random: &mut R) -> i32 {
        match *self {
            Self::Constant(c) => c,
            Self::VeryBiasedToBottom { min, max } => {
                let a = random.next_int_bounded(max - min + 1);
                let b = random.next_int_bounded(a + 1);
                min + random.next_int_bounded(b + 1)
            }
        }
    }
}

/// `VerticalAnchor`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerticalAnchor {
    /// A Y.
    Absolute(i32),
    /// Blocks above the lowest Y.
    AboveBottom(i32),
    /// Blocks below the highest Y.
    BelowTop(i32),
    /// Blocks above the sea level.
    RelativeToSeaLevel(i32),
}

impl VerticalAnchor {
    /// Reads an anchor from JSON: `{"absolute": 5}`, `{"above_bottom": 8}` and so on.
    ///
    /// # Errors
    /// When no known key is present.
    pub fn parse(v: &Value) -> Result<Self, DataError> {
        let offset = |key: &str| {
            v.get(key)
                .and_then(Value::as_i64)
                .and_then(|i| i32::try_from(i).ok())
        };
        if let Some(o) = offset("absolute") {
            Ok(Self::Absolute(o))
        } else if let Some(o) = offset("above_bottom") {
            Ok(Self::AboveBottom(o))
        } else if let Some(o) = offset("below_top") {
            Ok(Self::BelowTop(o))
        } else if let Some(o) = offset("relative_to_sea_level") {
            Ok(Self::RelativeToSeaLevel(o))
        } else {
            Err(bad("vertical anchor"))
        }
    }

    /// `resolveY(context)`.
    #[must_use]
    pub fn resolve(self, context: Anchors) -> i32 {
        match self {
            Self::Absolute(o) => o,
            Self::AboveBottom(o) => context.min_y + o,
            Self::BelowTop(o) => context.min_y + context.height - 1 - o,
            Self::RelativeToSeaLevel(o) => context.sea_level + o,
        }
    }
}

/// `HeightProvider`: uniform between two anchors (all that carvers use).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeightProvider {
    min: VerticalAnchor,
    max: VerticalAnchor,
}

impl HeightProvider {
    /// Reads a provider from JSON.
    ///
    /// # Errors
    /// When it is not a uniform provider.
    pub fn parse(v: &Value) -> Result<Self, DataError> {
        let ty = v.get("type").and_then(Value::as_str).unwrap_or_default();
        if ty.strip_prefix("minecraft:").unwrap_or(ty) != "uniform" {
            return Err(bad(&format!("height provider type {ty}")));
        }
        let anchor = |key: &str| VerticalAnchor::parse(v.get(key).ok_or_else(|| bad(key))?);
        Ok(Self {
            min: anchor("min_inclusive")?,
            max: anchor("max_inclusive")?,
        })
    }

    /// `sample(random, context)`: `Mth.randomBetweenInclusive`, or the minimum for an empty range.
    pub fn sample<R: RandomSource>(&self, random: &mut R, context: Anchors) -> i32 {
        let min = self.min.resolve(context);
        let max = self.max.resolve(context);
        if min > max {
            min
        } else {
            random.next_int_bounded(max - min + 1) + min
        }
    }
}
