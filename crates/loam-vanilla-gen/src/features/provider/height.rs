//! `HeightProvider`.

use serde_json::Value;

use super::{Weighted, bad, next_int, random_between, type_of};
use crate::carver::VerticalAnchor;
use crate::data::DataError;
use crate::random::RandomSource;
use crate::state::Anchors;

fn int(v: &Value, key: &str) -> Result<i32, DataError> {
    v.get(key)
        .and_then(Value::as_i64)
        .and_then(|i| i32::try_from(i).ok())
        .ok_or_else(|| bad(key))
}

/// `HeightProvider`.
#[derive(Clone, Debug)]
pub enum HeightProvider {
    /// One anchor.
    Constant(VerticalAnchor),
    /// Uniform between two anchors.
    Uniform(VerticalAnchor, VerticalAnchor),
    /// A trapezoid between two anchors.
    Trapezoid(VerticalAnchor, VerticalAnchor, i32),
    /// Biased to the bottom.
    BiasedToBottom(VerticalAnchor, VerticalAnchor, i32),
    /// Very biased to the bottom.
    VeryBiasedToBottom(VerticalAnchor, VerticalAnchor, i32),
    /// A weighted list.
    WeightedList(Weighted<HeightProvider>),
}

impl HeightProvider {
    /// Reads a provider; a bare anchor object is a constant.
    ///
    /// # Errors
    /// For an unknown type or a missing field.
    pub fn parse(v: &Value) -> Result<Self, DataError> {
        let anchor = |key: &str| VerticalAnchor::parse(v.get(key).ok_or_else(|| bad(key))?);
        let inner =
            || Ok::<i32, DataError>(v.get("inner").and_then(Value::as_i64).unwrap_or(1) as i32);
        if v.get("type").is_none() {
            return Ok(Self::Constant(VerticalAnchor::parse(v)?));
        }
        Ok(match type_of(v) {
            "constant" => Self::Constant(anchor("value")?),
            "uniform" => Self::Uniform(anchor("min_inclusive")?, anchor("max_inclusive")?),
            "trapezoid" => Self::Trapezoid(
                anchor("min_inclusive")?,
                anchor("max_inclusive")?,
                v.get("plateau").and_then(Value::as_i64).unwrap_or(0) as i32,
            ),
            "biased_to_bottom" => {
                Self::BiasedToBottom(anchor("min_inclusive")?, anchor("max_inclusive")?, inner()?)
            }
            "very_biased_to_bottom" => Self::VeryBiasedToBottom(
                anchor("min_inclusive")?,
                anchor("max_inclusive")?,
                inner()?,
            ),
            "weighted_list" => {
                let mut items = Vec::new();
                for e in v["distribution"].as_array().into_iter().flatten() {
                    items.push((Self::parse(&e["data"])?, int(e, "weight")?));
                }
                Self::WeightedList(Weighted::new(items))
            }
            other => return Err(bad(format!("height provider {other}"))),
        })
    }

    /// `sample(random, context)`.
    pub fn sample<R: RandomSource>(&self, random: &mut R, ctx: Anchors) -> i32 {
        match self {
            Self::Constant(a) => a.resolve(ctx),
            Self::Uniform(a, b) => {
                let (min, max) = (a.resolve(ctx), b.resolve(ctx));
                if min > max {
                    min
                } else {
                    random_between(random, min, max)
                }
            }
            Self::Trapezoid(a, b, plateau) => {
                let (min, max) = (a.resolve(ctx), b.resolve(ctx));
                if min > max {
                    return min;
                }
                let range = max - min;
                if *plateau >= range {
                    return random_between(random, min, max);
                }
                let start = (range - plateau) / 2;
                let end = range - start;
                min + random_between(random, 0, end) + random_between(random, 0, start)
            }
            Self::BiasedToBottom(a, b, inner) => {
                let (min, max) = (a.resolve(ctx), b.resolve(ctx));
                if max - min - inner < 0 {
                    return min;
                }
                let limit = random.next_int_bounded(max - min - inner + 1);
                random.next_int_bounded(limit + inner) + min
            }
            Self::VeryBiasedToBottom(a, b, inner) => {
                let (min, max) = (a.resolve(ctx), b.resolve(ctx));
                if max - min - inner < 0 {
                    return min;
                }
                let upper = next_int(random, min + inner, max);
                let biased = next_int(random, min, upper - 1);
                next_int(random, min, biased - 1 + inner)
            }
            Self::WeightedList(list) => list.pick(random).map_or(0, |p| p.sample(random, ctx)),
        }
    }
}
