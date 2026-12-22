//! `IntProvider`.

use serde_json::Value;

use super::{Weighted, bad, random_between, type_of};
use crate::data::DataError;
use crate::random::RandomSource;

fn int(v: &Value, key: &str) -> Result<i32, DataError> {
    v.get(key)
        .and_then(Value::as_i64)
        .and_then(|i| i32::try_from(i).ok())
        .ok_or_else(|| bad(key))
}

/// `IntProvider`.
#[derive(Clone, Debug)]
pub enum IntProvider {
    /// A fixed value.
    Constant(i32),
    /// `Mth.randomBetweenInclusive`.
    Uniform(i32, i32),
    /// `min + nextInt(nextInt(max - min + 1) + 1)`.
    BiasedToBottom(i32, i32),
    /// A source clamped to a range.
    Clamped(Box<IntProvider>, i32, i32),
    /// `clamp(mean + gaussian * deviation)`.
    ClampedNormal {
        /// The mean.
        mean: f32,
        /// The deviation.
        deviation: f32,
        /// The lowest value.
        min: i32,
        /// The highest value.
        max: i32,
    },
    /// A weighted list of providers.
    WeightedList(Weighted<IntProvider>),
    /// `TrapezoidInt`.
    Trapezoid {
        /// The lowest value.
        min: i32,
        /// The highest value.
        max: i32,
        /// The width of the flat top.
        plateau: i32,
    },
}

impl IntProvider {
    /// Reads a provider: a number or an object with a `type`.
    ///
    /// # Errors
    /// For an unknown type or a missing field.
    pub fn parse(v: &Value) -> Result<Self, DataError> {
        if let Some(c) = v.as_i64() {
            return i32::try_from(c).map(Self::Constant).map_err(|_| bad("int"));
        }
        Ok(match type_of(v) {
            "constant" => Self::Constant(int(v, "value")?),
            "uniform" => Self::Uniform(int(v, "min_inclusive")?, int(v, "max_inclusive")?),
            "biased_to_bottom" => {
                Self::BiasedToBottom(int(v, "min_inclusive")?, int(v, "max_inclusive")?)
            }
            "clamped" => Self::Clamped(
                Box::new(Self::parse(&v["source"])?),
                int(v, "min_inclusive")?,
                int(v, "max_inclusive")?,
            ),
            "clamped_normal" => Self::ClampedNormal {
                mean: v["mean"].as_f64().ok_or_else(|| bad("mean"))? as f32,
                deviation: v["deviation"].as_f64().ok_or_else(|| bad("deviation"))? as f32,
                min: int(v, "min_inclusive")?,
                max: int(v, "max_inclusive")?,
            },
            "weighted_list" => {
                let mut items = Vec::new();
                for e in v["distribution"].as_array().into_iter().flatten() {
                    items.push((Self::parse(&e["data"])?, int(e, "weight")?));
                }
                Self::WeightedList(Weighted::new(items))
            }
            "trapezoid" => Self::Trapezoid {
                min: int(v, "min")?,
                max: int(v, "max")?,
                plateau: int(v, "plateau")?,
            },
            other => return Err(bad(format!("int provider {other}"))),
        })
    }

    /// `sample(random)`.
    pub fn sample<R: RandomSource>(&self, random: &mut R) -> i32 {
        match self {
            Self::Constant(c) => *c,
            Self::Uniform(min, max) => random_between(random, *min, *max),
            Self::BiasedToBottom(min, max) => {
                let n = random.next_int_bounded(max - min + 1);
                min + random.next_int_bounded(n + 1)
            }
            Self::Clamped(source, min, max) => {
                i64::from(source.sample(random)).clamp(i64::from(*min), i64::from(*max)) as i32
            }
            Self::ClampedNormal {
                mean,
                deviation,
                min,
                max,
            } => {
                // Mth.normal: mean + gaussian * deviation, in floats.
                let value = mean + random.next_gaussian() as f32 * deviation;
                f64::from(value).clamp(f64::from(*min), f64::from(*max)) as i32
            }
            Self::WeightedList(list) => list.pick(random).map_or(0, |p| p.sample(random)),
            Self::Trapezoid { min, max, plateau } => {
                if *plateau == 0 && *max == -*min {
                    random.next_int_bounded(max + 1) - random.next_int_bounded(max + 1)
                } else {
                    let range = max - min;
                    if *plateau == range {
                        random_between(random, *min, *max)
                    } else {
                        let start = (range - plateau) / 2;
                        let end = range - start;
                        min + random_between(random, 0, end) + random_between(random, 0, start)
                    }
                }
            }
        }
    }

    /// The lowest value the provider can return.
    #[must_use]
    pub fn min_inclusive(&self) -> i32 {
        match self {
            Self::Constant(c) => *c,
            Self::Uniform(min, _) | Self::BiasedToBottom(min, _) | Self::Trapezoid { min, .. } => {
                *min
            }
            Self::ClampedNormal { min, .. } => *min,
            Self::Clamped(source, min, _) => (*min).max(source.min_inclusive()),
            Self::WeightedList(l) => l
                .items()
                .iter()
                .map(|e| e.0.min_inclusive())
                .min()
                .unwrap_or(0),
        }
    }

    /// The highest value the provider can return.
    #[must_use]
    pub fn max_inclusive(&self) -> i32 {
        match self {
            Self::Constant(c) => *c,
            Self::Uniform(_, max) | Self::BiasedToBottom(_, max) | Self::Trapezoid { max, .. } => {
                *max
            }
            Self::ClampedNormal { max, .. } => *max,
            Self::Clamped(source, _, max) => (*max).min(source.max_inclusive()),
            Self::WeightedList(l) => l
                .items()
                .iter()
                .map(|e| e.0.max_inclusive())
                .max()
                .unwrap_or(0),
        }
    }
}
