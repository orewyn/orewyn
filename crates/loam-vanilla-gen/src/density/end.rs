//! The density functions that the End uses: `end_outer_islands`, `distance_to_point` and `slice`.

use std::sync::Arc;

use serde_json::Value;

use super::compile::child;
use super::sampler::Sampler;
use crate::data::DataError;
use crate::noise::{Noise, SimplexNoise};
use crate::random::{LegacyRandom, RandomSource};
use crate::state::RandomState;
use crate::volume::Volume;

/// `EndIslandFunction.Sampler`: the outer islands, a simplex noise on a grid of 16 blocks.
#[derive(Clone)]
pub struct EndIslands(Arc<SimplexNoise>);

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

    /// The volume path: one value for each column.
    pub(super) fn sample_volume(&self, out: &mut [f32], volume: &Volume) {
        for x in 0..volume.size_x {
            for z in 0..volume.size_z {
                let value = self.sample_value(volume.block_x(x), volume.block_z(z));
                let start = volume.index(x, 0, z);
                out[start..start + volume.size_y].fill(value);
            }
        }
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
                || noise.get2(total_x as f64, total_z as f64) >= -0.9
            {
                continue;
            }
            let size =
                ((total_x as f32).abs() * 3439.0 + (total_z as f32).abs() * 147.0) % 13.0 + 9.0;
            let xd = (sub_x - dx * 2) as f32;
            let zd = (sub_z - dz * 2) as f32;
            let value = 100.0 - f64::from(xd * xd + zd * zd).sqrt() as f32 * size;
            best = best.max(value.clamp(-100.0, 80.0));
        }
    }
    best
}

/// The distance metrics of `distance_to_point`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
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
            Self::Euclidean => f64::from(squared).sqrt() as f32,
            Self::EuclideanSquared => squared,
            Self::Manhattan => x.abs() + y.abs() + z.abs(),
            Self::Chebyshev => x.abs().max(y.abs()).max(z.abs()),
        }
    }
}

/// Compiles `end_outer_islands`.
pub(super) fn end_outer_islands(state: &RandomState) -> Sampler {
    Sampler::EndIslands(EndIslands::new(state.seed()))
}

/// Compiles `distance_to_point`.
pub(super) fn distance_to_point(v: &Value) -> Result<Sampler, DataError> {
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
    Ok(Sampler::DistanceToPoint(point, metric))
}

/// Compiles `slice`: the input at a fixed coordinate.
pub(super) fn slice(state: &RandomState, v: &Value) -> Result<Sampler, DataError> {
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
    let input = child(state, v, "input", "slice")?.sampler;
    Ok(Sampler::SliceY(Box::new(input), at))
}
