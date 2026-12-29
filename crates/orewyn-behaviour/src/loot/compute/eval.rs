//! The value of a provider. The order of random draws is vanilla's.

use super::{Holder, Number, Provider};
use crate::vanilla::loot::roll::Env;

/// The most trials of a `binomial` provider, so that one call cannot stall a tick.
const MAX_TRIALS: i32 = 1 << 20;

/// What a `score` provider reads.
pub(crate) struct Scores<'a> {
    /// The holder of the context, if the caller named one.
    pub(crate) holder: Option<&'a str>,
    /// The score of a holder in an objective, if it has one.
    pub(crate) read: &'a dyn Fn(&str, &str) -> Option<i32>,
}

impl<T: Number> Provider<T> {
    /// The value, or `None` where vanilla throws an `ArithmeticException`.
    pub(crate) fn get(&self, env: &mut Env<'_, '_>, scores: &Scores<'_>) -> Option<T> {
        match self {
            Self::Constant(value) => Some(*value),
            Self::Uniform(min, max) => {
                let min = min.get(env, scores)?;
                let max = max.get(env, scores)?;
                Some(T::uniform(env.random, min, max))
            }
            Self::Binomial(n, p) => T::score(binomial(n, p, env, scores)?),
            Self::Unary(op, input) => op(input.get(env, scores)?),
            Self::Binary(op, left, right) => op(left.get(env, scores)?, right.get(env, scores)?),
            Self::Aggregate(op, inputs) => {
                let values = inputs.iter().map(|i| i.get(env, scores));
                op(&values.collect::<Option<Vec<_>>>()?)
            }
            Self::Convert(input) => T::convert(input.get(env, scores)?),
            Self::Cases(cases, default) => {
                let found = cases.iter().find(|(condition, _)| condition.test(env));
                found
                    .map_or(&**default, |(_, value)| value)
                    .get(env, scores)
            }
            Self::Weighted(list) => {
                let total = list.iter().map(|(weight, _)| weight).sum();
                let mut left = env.random.int(total);
                let found = list.iter().find(|(weight, _)| {
                    left -= weight;
                    left < 0
                })?;
                found.1.get(env, scores)
            }
            Self::Score(holder, objective, fallback) => {
                let holder = match holder {
                    Holder::Fixed(name) => Some(name.as_str()),
                    Holder::Context => scores.holder,
                };
                match holder.and_then(|h| (scores.read)(h, objective)) {
                    Some(score) => T::score(score),
                    None => fallback.get(env, scores),
                }
            }
        }
    }

    /// Adds the offsets at which the conditions ask the world.
    pub(crate) fn offsets(&self, out: &mut Vec<[i32; 3]>) {
        match self {
            Self::Constant(_) => {}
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
            Self::Score(_, _, fallback) => fallback.offsets(out),
        }
    }
}

fn binomial(
    n: &Provider<i32>,
    p: &Provider<f32>,
    env: &mut Env<'_, '_>,
    scores: &Scores<'_>,
) -> Option<i32> {
    let n = n.get(env, scores)?;
    let p = p.get(env, scores).filter(|p| p.is_finite())?;
    (n <= MAX_TRIALS).then(|| (0..n).fold(0, |hits, _| hits + i32::from(env.random.float() < p)))
}
