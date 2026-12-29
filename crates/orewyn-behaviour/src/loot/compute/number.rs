//! What the two number types of a provider do, and what ints do. `None` is vanilla's
//! `ArithmeticException`.

use orewyn_shared::world::loot::StoredNumber;
use serde_json::Value;

use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::json;
use crate::vanilla::loot::named::What;
use crate::vanilla::loot::random::LootRandom;

pub(crate) type Unary<T> = fn(T) -> Option<T>;
pub(crate) type Binary<T> = fn(T, T) -> Option<T>;
pub(crate) type Aggregate<T> = fn(&[T]) -> Option<T>;

/// An `i32` or an `f32`.
pub(crate) trait Number: Copy + std::fmt::Debug + Default {
    /// The other of the two.
    type Other: Number<Other = Self>;
    /// The named files of this type.
    const WHAT: What;
    /// The type that reads the other one.
    const CONVERT: &'static str;

    fn constant(value: &Value, at: &str) -> Result<Self, LootError>;
    fn unary(kind: &str) -> Option<Unary<Self>>;
    fn binary(kind: &str) -> Option<Binary<Self>>;
    fn aggregate(kind: &str) -> Option<Aggregate<Self>>;
    /// A number from `min` to `max`, and no draw when there is nothing to choose.
    fn uniform(random: &mut dyn LootRandom, min: Self, max: Self) -> Self;
    fn convert(other: Self::Other) -> Option<Self>;
    fn score(score: i32) -> Option<Self>;
    /// A stored number, as Java's `intValue` or `floatValue` gives it.
    fn stored(number: StoredNumber) -> Self;
    /// The value of a float attribute; `None` for a type that has no such attribute.
    fn attribute(value: f32) -> Option<Self>;
}

impl Number for i32 {
    type Other = f32;
    const WHAT: What = What::IntProvider;
    const CONVERT: &'static str = "minecraft:from_float";

    fn constant(value: &Value, at: &str) -> Result<Self, LootError> {
        json::int(value, at)
    }

    fn unary(kind: &str) -> Option<Unary<Self>> {
        Some(match kind {
            "minecraft:abs" => i32::checked_abs,
            "minecraft:negate" => i32::checked_neg,
            _ => return None,
        })
    }

    fn binary(kind: &str) -> Option<Binary<Self>> {
        Some(match kind {
            "minecraft:sub" => i32::checked_sub,
            "minecraft:div" => i32::checked_div,
            "minecraft:floor_div" => floor_div,
            // Java's `%` gives 0 for the smallest number over -1.
            "minecraft:mod" => |a, b| (b != 0).then(|| a.wrapping_rem(b)),
            "minecraft:floor_mod" => floor_mod,
            "minecraft:pow" => power,
            _ => return None,
        })
    }

    fn aggregate(kind: &str) -> Option<Aggregate<Self>> {
        Some(match kind {
            "minecraft:add" => |v| i32::try_from(sum(v)).ok(),
            "minecraft:avg" => |v| {
                let count = i64::try_from(v.len()).ok()?;
                i32::try_from(sum(v).checked_div(count)?).ok()
            },
            // Java's `long` wraps.
            "minecraft:mul" => |v| {
                let product = v.iter().fold(1_i64, |p, v| p.wrapping_mul(i64::from(*v)));
                i32::try_from(product).ok()
            },
            "minecraft:min" => |v| Some(v.iter().copied().fold(Self::MAX, Ord::min)),
            "minecraft:max" => |v| Some(v.iter().copied().fold(Self::MIN, Ord::max)),
            _ => return None,
        })
    }

    fn uniform(random: &mut dyn LootRandom, min: Self, max: Self) -> Self {
        crate::vanilla::loot::random::between(random, min, max)
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java's cast to long, which saturates"
    )]
    fn convert(other: f32) -> Option<Self> {
        other
            .is_finite()
            .then_some(other as i64)
            .and_then(|v| Self::try_from(v).ok())
    }

    fn score(score: i32) -> Option<Self> {
        Some(score)
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "Java's casts: a long wraps, a float saturates"
    )]
    fn stored(number: StoredNumber) -> Self {
        match number {
            StoredNumber::Whole(v) => v as Self,
            StoredNumber::Single(v) => v as Self,
            StoredNumber::Double(v) => v as Self,
        }
    }

    fn attribute(_: f32) -> Option<Self> {
        None
    }
}

fn sum(values: &[i32]) -> i64 {
    values.iter().map(|v| i64::from(*v)).sum()
}

fn floor_div(a: i32, b: i32) -> Option<i32> {
    let quotient = a.checked_div(b)?;
    let down = a.wrapping_rem(b) != 0 && (a < 0) != (b < 0);
    Some(quotient - i32::from(down))
}

fn floor_mod(a: i32, b: i32) -> Option<i32> {
    let rest = (b != 0).then(|| a.wrapping_rem(b))?;
    Some(if rest != 0 && (rest < 0) != (b < 0) {
        rest + b
    } else {
        rest
    })
}

/// `Math.powExact`; 0 to the power of 0 is refused, and so is a negative exponent.
fn power(base: i32, exponent: i32) -> Option<i32> {
    if base == 0 && exponent == 0 {
        return None;
    }
    base.checked_pow(u32::try_from(exponent).ok()?)
}
