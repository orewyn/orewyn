//! The density functions that the End uses: `end_outer_islands`, `distance_to_point` and `slice`.

use crate::vanilla::worldgen::math::java;
use std::fmt;
use std::sync::Arc;

use serde_json::Value;

use super::compile::Builder;
use super::node::Node;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::noise::{Noise, SimplexNoise};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};
use crate::vanilla::worldgen::state::RandomState;

/// `EndIslandFunction.Sampler`: the outer islands, a simplex noise on a grid of 16 blocks.
#[derive(Clone)]
pub(super) struct EndIslands(Arc<SimplexNoise>);

impl EndIslands {
    fn new(seed: i64) -> Self {
        let mut random = LegacyRandom::new(seed);
        random.consume_count(17_292);
        Self(Arc::new(SimplexNoise::new(&mut random, true)))
    }

    /// The value of the column at a block position.
    pub(super) fn sample_value(&self, x: i32, z: i32) -> f32 {
        (height_value(&self.0, x / 8, z / 8) - 8.0) / 128.0
    }
}

impl fmt::Debug for EndIslands {
    /// The noise by its address, which is what makes two nodes equal.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:p}", Arc::as_ptr(&self.0))
    }
}

/// `EndIslandFunction.getHeightValue`: the highest of the islands within 12 cells.
fn height_value(noise: &SimplexNoise, x: i32, z: i32) -> f32 {
    let (cell_x, cell_z) = (x / 2, z / 2);
    let (sub_x, sub_z) = (x % 2, z % 2);
    let mut best = -100.0_f32;
    for dx in -12..=12 {
        for dz in -12..=12 {
            let total_x = i64::from(cell_x + dx);
            let total_z = i64::from(cell_z + dz);
            // The main island fills the middle, so there are no outer islands there.
            if total_x * total_x + total_z * total_z <= 4096
                || noise.get2(java::l2d(total_x), java::l2d(total_z)) >= -0.9
            {
                continue;
            }
            let size =
                (java::l2f(total_x).abs() * 3439.0 + java::l2f(total_z).abs() * 147.0) % 13.0 + 9.0;
            let xd = java::i2f(sub_x - dx * 2);
            let zd = java::i2f(sub_z - dz * 2);
            let value = 100.0 - java::d2f(f64::from(xd * xd + zd * zd).sqrt()) * size;
            best = best.max(value.clamp(-100.0, 80.0));
        }
    }
    best
}

/// The distance metrics of `distance_to_point`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Metric {
    /// `euclidean`.
    Euclidean,
    /// `euclidean_squared`.
    EuclideanSquared,
    /// `manhattan`.
    Manhattan,
    /// `chebyshev`.
    Chebyshev,
}

impl Metric {
    /// The length of the offset `(x, y, z)`.
    pub(super) fn compute(self, x: f32, y: f32, z: f32) -> f32 {
        let squared = x * x + y * y + z * z;
        match self {
            Self::Euclidean => java::d2f(f64::from(squared).sqrt()),
            Self::EuclideanSquared => squared,
            Self::Manhattan => x.abs() + y.abs() + z.abs(),
            Self::Chebyshev => x.abs().max(y.abs()).max(z.abs()),
        }
    }
}

/// Compiles `end_outer_islands`.
pub(super) fn end_outer_islands(state: &RandomState) -> Node {
    Node::EndIslands(EndIslands::new(state.seed()))
}

/// Compiles `distance_to_point`.
pub(super) fn distance_to_point(v: &Value) -> Result<Node, DataError> {
    let bad = |what: &str| DataError::invalid(format!("distance_to_point: {what}"));
    let mut point = [0_i32; 3];
    let list = v.get("point").and_then(Value::as_array);
    for (i, slot) in point.iter_mut().enumerate() {
        *slot = list
            .and_then(|l| l.get(i))
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(|| bad("bad point"))?;
    }
    let metric = match v.get("metric").and_then(Value::as_str) {
        Some("euclidean") => Metric::Euclidean,
        Some("euclidean_squared") => Metric::EuclideanSquared,
        Some("manhattan") => Metric::Manhattan,
        Some("chebyshev") => Metric::Chebyshev,
        _ => return Err(bad("unknown metric")),
    };
    Ok(Node::DistanceToPoint(point, metric))
}

/// Compiles `slice`: the input at a fixed coordinate.
pub(super) fn slice(b: &mut Builder, v: &Value) -> Result<Node, DataError> {
    // ponytail: the Y axis only, the one the data uses. Upgrade path: the X, Z and XZ samplers
    // of `SliceFunction`.
    if v.get("axis").and_then(Value::as_str) != Some("y") {
        return Err(DataError::invalid("slice: only the y axis is ported"));
    }
    let at = v
        .get("coordinate")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(|| DataError::invalid("slice: missing `coordinate`"))?;
    Ok(Node::SliceY(b.child(v, "input", "slice")?.id, at))
}
