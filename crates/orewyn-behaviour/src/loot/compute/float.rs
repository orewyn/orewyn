//! What floats do in a provider.

use orewyn_shared::world::loot::StoredNumber;
use serde_json::Value;

use super::number::{Aggregate, Binary, Number, Unary};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::json;
use crate::vanilla::loot::named::What;
use crate::vanilla::loot::random::LootRandom;
use crate::vanilla::worldgen::math;

impl Number for f32 {
    type Other = i32;
    const WHAT: What = What::FloatProvider;
    const CONVERT: &'static str = "minecraft:from_int";

    fn constant(value: &Value, at: &str) -> Result<Self, LootError> {
        json::float(value, at)
    }

    fn unary(kind: &str) -> Option<Unary<Self>> {
        Some(match kind {
            "minecraft:abs" => |v| Some(v.abs()),
            "minecraft:negate" => |v| Some(-v),
            "minecraft:sqrt" => |v| Some(v.sqrt()),
            "minecraft:sin" => |v| Some(math::sin(f64::from(v))),
            "minecraft:cos" => |v| Some(math::cos(f64::from(v))),
            "minecraft:floor" => |v| Some(v.floor()),
            "minecraft:ceil" => |v| Some(through_int(v.ceil())),
            "minecraft:round" => |v| Some(round(v)),
            "minecraft:truncate" => |v| Some(v.trunc()),
            _ => return None,
        })
    }

    fn binary(kind: &str) -> Option<Binary<Self>> {
        Some(match kind {
            "minecraft:sub" => |a, b| Some(a - b),
            "minecraft:div" => |a, b| Some(a / b),
            "minecraft:mod" => |a, b| (b != 0.0).then(|| a % b),
            "minecraft:pow" => |a, b| {
                #[expect(clippy::cast_possible_truncation, reason = "Java narrows the double")]
                let power = f64::from(a).powf(f64::from(b)) as f32;
                (a != 0.0 || b != 0.0).then_some(power)
            },
            _ => return None,
        })
    }

    fn aggregate(kind: &str) -> Option<Aggregate<Self>> {
        Some(match kind {
            "minecraft:add" => |v| Some(v.iter().fold(0.0, |a, b| a + b)),
            "minecraft:mul" => |v| Some(v.iter().fold(1.0, |a, b| a * b)),
            "minecraft:avg" => |v| {
                #[expect(clippy::cast_precision_loss, reason = "Java's division by an int")]
                let count = v.len() as f32;
                Some(v.iter().fold(0.0, |a, b| a + b) / count)
            },
            "minecraft:length" => |v| Some(v.iter().fold(0.0, |a, b| a + b * b).sqrt()),
            // Java's `Math.min` and `max` keep a NaN.
            "minecraft:min" => |v| Some(v.iter().fold(Self::MAX, |a, &b| nan_or(a.min(b), b))),
            "minecraft:max" => |v| Some(v.iter().fold(Self::MIN, |a, &b| nan_or(a.max(b), b))),
            _ => return None,
        })
    }

    fn uniform(random: &mut dyn LootRandom, min: Self, max: Self) -> Self {
        if min >= max {
            min
        } else {
            random.float() * (max - min) + min
        }
    }

    #[expect(clippy::cast_precision_loss, reason = "Java widens the int")]
    fn convert(other: i32) -> Option<Self> {
        Some(other as f32)
    }

    fn score(_: i32) -> Option<Self> {
        None
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "Java's casts to float"
    )]
    fn stored(number: StoredNumber) -> Self {
        match number {
            StoredNumber::Whole(v) => v as Self,
            StoredNumber::Single(v) => v,
            StoredNumber::Double(v) => v as Self,
        }
    }

    fn attribute(value: f32) -> Option<Self> {
        Some(value)
    }
}

fn nan_or(value: f32, other: f32) -> f32 {
    if other.is_nan() { other } else { value }
}

/// Java's `(float) (int) value`.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "Java's casts, which saturate"
)]
fn through_int(value: f32) -> f32 {
    value as i32 as f32
}

/// `Math.round`: halves go up.
fn round(value: f32) -> f32 {
    let down = value.floor();
    through_int(if value - down >= 0.5 {
        down + 1.0
    } else {
        down
    })
}
