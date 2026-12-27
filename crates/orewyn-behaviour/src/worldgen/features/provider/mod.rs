//! Value providers of features: int, height and weighted lists.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

mod float;
mod height;
mod int;

pub use float::{FloatProvider, clamped_normal};
pub use height::HeightProvider;
pub use int::IntProvider;

use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::RandomSource;

pub(super) fn bad(what: impl Into<String>) -> DataError {
    DataError::invalid(format!("feature data: {}", what.into()))
}

/// A required integer field.
pub(super) fn int(v: &Value, key: &str) -> Result<i32, DataError> {
    v.get(key)
        .and_then(Value::as_i64)
        .and_then(|i| i32::try_from(i).ok())
        .ok_or_else(|| bad(key))
}

/// An integer field with a default.
pub(super) fn int_or(v: &Value, key: &str, default: i32) -> i32 {
    int(v, key).unwrap_or(default)
}

/// A required number field.
pub(super) fn float(v: &Value, key: &str) -> Result<f32, DataError> {
    v[key].as_f64().map(java::d2f).ok_or_else(|| bad(key))
}

/// A required int provider field.
pub(super) fn int_provider(v: &Value, key: &str) -> Result<IntProvider, DataError> {
    IntProvider::parse(v.get(key).ok_or_else(|| bad(key))?)
}

/// The name of a `type` field without its namespace.
pub(super) fn type_of(v: &Value) -> &str {
    let ty = v.get("type").and_then(Value::as_str).unwrap_or_default();
    ty.strip_prefix("minecraft:").unwrap_or(ty)
}

/// A list of values with weights, drawn as vanilla does.
#[derive(Clone, Debug)]
pub struct Weighted<T> {
    items: Vec<(T, i32)>,
    total: i32,
}

impl<T> Weighted<T> {
    /// A list from entries; zero weights are dropped.
    #[must_use]
    pub fn new(items: Vec<(T, i32)>) -> Self {
        let items: Vec<(T, i32)> = items.into_iter().filter(|e| e.1 > 0).collect();
        let total = items.iter().map(|e| e.1).sum();
        Self { items, total }
    }

    /// `getRandomOrThrow(random)`; `None` for an empty list.
    pub fn pick<R: RandomSource>(&self, random: &mut R) -> Option<&T> {
        if self.total == 0 {
            return None;
        }
        let mut selection = random.next_int_bounded(self.total);
        for (value, weight) in &self.items {
            selection -= weight;
            if selection < 0 {
                return Some(value);
            }
        }
        None
    }

    /// The entries.
    #[must_use]
    pub fn items(&self) -> &[(T, i32)] {
        &self.items
    }
}

/// A number from `min` to `max`, both included.
pub fn random_between<R: RandomSource>(random: &mut R, min: i32, max: i32) -> i32 {
    random.next_int_bounded(max - min + 1) + min
}

/// `Mth.nextInt(random, min, max)`: `min` when the range is empty.
pub fn next_int<R: RandomSource>(random: &mut R, min: i32, max: i32) -> i32 {
    if min >= max {
        min
    } else {
        random.next_int_bounded(max - min + 1) + min
    }
}

/// A shuffle with vanilla's draws.
pub fn shuffle<T, R: RandomSource>(list: &mut [T], random: &mut R) {
    for i in (2..=list.len()).rev() {
        let to = java::index(random.next_int_bounded(java::count(i)));
        list.swap(i - 1, to);
    }
}
