//! The value of a provider. The order of random draws is vanilla's.

use orewyn_model::wire::nbt::path::NbtPath;
use orewyn_shared::world::loot::StoredNumber;

use super::{Holder, Number, Provider};
use crate::vanilla::loot::environment::Attribute;
use crate::vanilla::loot::roll::Env;

/// The most trials of a `binomial` provider, so that one call cannot stall a tick.
const MAX_TRIALS: i32 = 1 << 20;

/// What a provider reads of the running world.
pub(crate) struct Reads<'a> {
    /// The holder of the context, if the caller named one.
    pub(crate) holder: Option<&'a str>,
    /// The score of a holder in an objective, if it has one.
    pub(crate) score: &'a dyn Fn(&str, &str) -> Option<i32>,
    /// The number at a path of a command storage, if there is one there.
    pub(crate) storage: &'a dyn Fn(&str, &NbtPath) -> Option<StoredNumber>,
    /// The value of an environment attribute.
    pub(crate) attribute: &'a dyn Fn(&Attribute) -> f32,
}

impl<T: Number> Provider<T> {
    /// The value, or `None` where vanilla throws an `ArithmeticException`.
    pub(crate) fn get(&self, env: &mut Env<'_, '_>, reads: &Reads<'_>) -> Option<T> {
        match self {
            Self::Constant(value) => Some(*value),
            Self::Uniform(min, max) => {
                let min = min.get(env, reads)?;
                let max = max.get(env, reads)?;
                Some(T::uniform(env.random, min, max))
            }
            Self::Binomial(n, p) => T::score(binomial(n, p, env, reads)?),
            Self::Unary(op, input) => op(input.get(env, reads)?),
            Self::Binary(op, left, right) => op(left.get(env, reads)?, right.get(env, reads)?),
            Self::Aggregate(op, inputs) => {
                let values = inputs.iter().map(|i| i.get(env, reads));
                op(&values.collect::<Option<Vec<_>>>()?)
            }
            Self::Convert(input) => T::convert(input.get(env, reads)?),
            Self::Cases(cases, default) => {
                let found = cases.iter().find(|(condition, _)| condition.test(env));
                found.map_or(&**default, |(_, value)| value).get(env, reads)
            }
            Self::Weighted(list) => {
                let total = list.iter().map(|(weight, _)| weight).sum();
                let mut left = env.random.int(total);
                let found = list.iter().find(|(weight, _)| {
                    left -= weight;
                    left < 0
                })?;
                found.1.get(env, reads)
            }
            Self::Score(holder, objective, fallback) => {
                let holder = match holder {
                    Holder::Fixed(name) => Some(name.as_str()),
                    Holder::Context => reads.holder,
                };
                match holder.and_then(|h| (reads.score)(h, objective)) {
                    Some(score) => T::score(score),
                    None => fallback.get(env, reads),
                }
            }
            Self::Storage(id, path, fallback) => match (reads.storage)(id, path) {
                Some(number) => Some(T::stored(number)),
                None => fallback.get(env, reads),
            },
            Self::Attribute(attribute) => T::attribute((reads.attribute)(attribute)),
        }
    }

    /// Adds the offsets at which the conditions ask the world.
    pub(crate) fn offsets(&self, out: &mut Vec<[i32; 3]>) {
        match self {
            Self::Constant(_) | Self::Attribute(_) => {}
            Self::Uniform(a, b) | Self::Binary(_, a, b) => {
                a.offsets(out);
                b.offsets(out);
            }
            Self::Binomial(n, p) => {
                n.offsets(out);
                p.offsets(out);
            }
            Self::Unary(_, input) => input.offsets(out),
            Self::Aggregate(_, inputs) => inputs.iter().for_each(|i| i.offsets(out)),
            Self::Convert(input) => input.offsets(out),
            Self::Cases(cases, default) => {
                for (condition, value) in cases {
                    condition.offsets(out);
                    value.offsets(out);
                }
                default.offsets(out);
            }
            Self::Weighted(list) => list.iter().for_each(|(_, v)| v.offsets(out)),
            Self::Score(_, _, fallback) | Self::Storage(_, _, fallback) => fallback.offsets(out),
        }
    }
}

fn binomial(
    n: &Provider<i32>,
    p: &Provider<f32>,
    env: &mut Env<'_, '_>,
    reads: &Reads<'_>,
) -> Option<i32> {
    let n = n.get(env, reads)?;
    let p = p.get(env, reads).filter(|p| p.is_finite())?;
    (n <= MAX_TRIALS).then(|| (0..n).fold(0, |hits, _| hits + i32::from(env.random.float() < p)))
}
