//! The number providers that a command or a plugin evaluates: every type of vanilla's
//! `context_int_provider` and `context_float_provider`
//! ([loot](../../../../docs/design/loot.md#number-providers)).
//!
//! `ponytail:` loot tables still read their own few providers ([`number`](super::number)).
//! Upgrade path: a table holds these.

mod eval;
mod float;
mod number;
mod parse;

use orewyn_model::wire::nbt::path::NbtPath;
use serde_json::Value;

use crate::vanilla::loot::condition::Condition;
use crate::vanilla::loot::environment::Attribute;

pub(crate) use eval::Reads;
pub(crate) use number::Number;

/// Whose score a `score` provider reads.
#[derive(Clone, Debug)]
pub(crate) enum Holder {
    /// The holder that the caller names: vanilla's entity of the context.
    Context,
    Fixed(String),
}

/// A provider of the number type `T`.
#[derive(Clone, Debug)]
pub(crate) enum Provider<T: Number> {
    Constant(T),
    Uniform(Box<Provider<T>>, Box<Provider<T>>),
    Binomial(Box<Provider<i32>>, Box<Provider<f32>>),
    Unary(fn(T) -> Option<T>, Box<Provider<T>>),
    Binary(fn(T, T) -> Option<T>, Box<Provider<T>>, Box<Provider<T>>),
    Aggregate(fn(&[T]) -> Option<T>, Vec<Provider<T>>),
    /// `from_float` of an int, `from_int` of a float.
    Convert(Box<Provider<T::Other>>),
    /// The first case whose condition holds, else the last provider.
    Cases(Vec<(Condition, Provider<T>)>, Box<Provider<T>>),
    Weighted(Vec<(i32, Provider<T>)>),
    Score(Holder, String, Box<Provider<T>>),
    /// The number of a command storage at a path, else the last provider.
    Storage(String, NbtPath, Box<Provider<T>>),
    /// An environment attribute. Only a float provider has one.
    Attribute(&'static Attribute),
}

/// The JSON of a provider that is written out; `None` if `text` is a name.
pub(crate) fn written(text: &str) -> Option<Value> {
    serde_json::from_str(text).ok()
}
