//! `CubicSpline`: a spline whose coordinate is a density function, and whose values are
//! constants or splines.

use serde_json::Value;

use super::compile::node_sampler;
use super::java_float::lerp;
use super::sampler::Sampler;
use crate::data::DataError;
use crate::state::RandomState;
use crate::volume::Volume;

/// `CubicSpline`.
#[derive(Clone)]
pub enum Spline {
    /// A constant.
    Constant(f32),
    /// A spline over a coordinate.
    Multipoint {
        /// The input of the spline.
        coordinate: Box<Sampler>,
        /// Where the points are, ascending.
        locations: Vec<f32>,
        /// The value at each point.
        values: Vec<Spline>,
        /// The slope at each point.
        derivatives: Vec<f32>,
    },
}

impl Spline {
    /// Reads a spline: a number, or an object with `coordinate` and `points`.
    pub(super) fn parse(state: &RandomState, json: &Value) -> Result<Self, DataError> {
        let Some(object) = json.as_object() else {
            let value = json
                .as_f64()
                .ok_or_else(|| DataError::invalid("spline: expected a number or an object"))?;
            return Ok(Self::Constant(value as f32));
        };
        let coordinate = object
            .get("coordinate")
            .ok_or_else(|| DataError::invalid("spline: missing `coordinate`"))?;
        let coordinate = Box::new(node_sampler(state, coordinate)?);
        let points = object
            .get("points")
            .and_then(Value::as_array)
            .ok_or_else(|| DataError::invalid("spline: missing `points`"))?;
        if points.is_empty() {
            return Err(DataError::invalid(
                "spline: a multipoint spline needs points",
            ));
        }
        let (mut locations, mut values, mut derivatives) = (Vec::new(), Vec::new(), Vec::new());
        for point in points {
            let number = |key: &str| {
                point
                    .get(key)
                    .and_then(Value::as_f64)
                    .map(|f| f as f32)
                    .ok_or_else(|| DataError::invalid(format!("spline point: missing `{key}`")))
            };
            locations.push(number("location")?);
            derivatives.push(number("derivative")?);
            values.push(Self::parse(
                state,
                point
                    .get("value")
                    .ok_or_else(|| DataError::invalid("spline point: missing `value`"))?,
            )?);
        }
        Ok(Self::Multipoint {
            coordinate,
            locations,
            values,
            derivatives,
        })
    }

    /// `CubicSpline.sample` at a block position.
    pub(super) fn sample(&self, x: i32, y: i32, z: i32) -> f32 {
        self.sample_with(&|s: &Sampler| s.sample_value(x, y, z))
    }

    /// `CubicSpline.sample`, reading each coordinate through `coordinate_value`.
    pub(super) fn sample_with(&self, coordinate_value: &dyn Fn(&Sampler) -> f32) -> f32 {
        let Self::Multipoint {
            coordinate,
            locations,
            values,
            derivatives,
        } = self
        else {
            return match self {
                Self::Constant(v) => *v,
                Self::Multipoint { .. } => 0.0,
            };
        };
        let input = coordinate_value(coordinate);
        if input.is_nan() {
            return f32::NAN;
        }
        let last = locations.len() - 1;
        let extend = |i: usize| {
            let value = values[i].sample_with(coordinate_value);
            if derivatives[i] == 0.0 {
                value
            } else {
                value + derivatives[i] * (input - locations[i])
            }
        };
        if input <= locations[0] {
            return extend(0);
        }
        if input >= locations[last] {
            return extend(last);
        }
        let mut i2 = 1;
        while i2 < locations.len() - 1 && input >= locations[i2] {
            i2 += 1;
        }
        let i1 = i2 - 1;
        let (x1, x2) = (locations[i1], locations[i2]);
        let (y1, y2) = (
            values[i1].sample_with(coordinate_value),
            values[i2].sample_with(coordinate_value),
        );
        let dx = x2 - x1;
        let dy = y2 - y1;
        let t = (input - x1) / dx;
        let a = derivatives[i1] * dx - dy;
        let b = -derivatives[i2] * dx + dy;
        lerp(t, y1, y2) + t * (1.0 - t) * lerp(t, a, b)
    }
}

impl Spline {
    fn collect<'a>(&'a self, out: &mut Vec<&'a Sampler>) {
        if let Self::Multipoint {
            coordinate, values, ..
        } = self
        {
            out.push(coordinate);
            for v in values {
                v.collect(out);
            }
        }
    }

    /// The volume path: every coordinate is sampled as a volume once, then the spline is
    /// evaluated at each point from those buffers.
    pub(super) fn sample_volume(&self, out: &mut [f32], volume: &Volume) {
        let mut coordinates = Vec::new();
        self.collect(&mut coordinates);
        let buffers: Vec<(*const Sampler, Vec<f32>)> = coordinates
            .into_iter()
            .map(|c| {
                let mut b = vec![0.0_f32; volume.size()];
                c.sample_volume(&mut b, volume);
                (std::ptr::from_ref(c), b)
            })
            .collect();
        for (i, o) in out.iter_mut().enumerate().take(volume.size()) {
            *o = self.sample_with(&|c: &Sampler| {
                let p = std::ptr::from_ref(c);
                buffers
                    .iter()
                    .find(|(q, _)| *q == p)
                    .map_or(f32::NAN, |(_, b)| b[i])
            });
        }
    }
}
