//! `CubicSpline`: a spline whose coordinate is a density function, and whose values are
//! constants or splines.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::compile::Builder;
use super::java_float::lerp;
use super::node::Id;
use crate::vanilla::worldgen::data::DataError;

/// `CubicSpline` with its coordinates, which are nodes of the graph.
#[derive(Debug)]
pub(super) struct Spline {
    coordinates: Vec<Id>,
    curve: Curve,
}

#[derive(Debug)]
pub(super) enum Curve {
    Constant(f32),
    Multipoint {
        /// The index of the input in [`Spline::coordinates`].
        coordinate: usize,
        /// Where the points are, ascending.
        locations: Vec<f32>,
        /// The value at each point.
        values: Vec<Curve>,
        /// The slope at each point.
        derivatives: Vec<f32>,
    },
}

impl Spline {
    /// Reads a spline: a number, or an object with `coordinate` and `points`. A constant
    /// spline is returned as its value.
    pub(super) fn parse(
        builder: &mut Builder,
        json: &Value,
    ) -> Result<Result<Self, f32>, DataError> {
        let mut coordinates = Vec::new();
        Ok(match Curve::parse(builder, json, &mut coordinates)? {
            Curve::Constant(c) => Err(c),
            curve @ Curve::Multipoint { .. } => Ok(Self { coordinates, curve }),
        })
    }

    /// The input nodes, each once.
    pub(super) fn coordinates(&self) -> &[Id] {
        &self.coordinates
    }

    /// `CubicSpline.sample`, reading coordinate `i` through `coordinate_value(i)`.
    pub(super) fn sample(&self, coordinate_value: &mut dyn FnMut(usize) -> f32) -> f32 {
        self.curve.sample(coordinate_value)
    }
}

impl Curve {
    fn parse(
        builder: &mut Builder,
        json: &Value,
        coordinates: &mut Vec<Id>,
    ) -> Result<Self, DataError> {
        let Some(object) = json.as_object() else {
            let value = json
                .as_f64()
                .ok_or_else(|| DataError::invalid("spline: expected a number or an object"))?;
            return Ok(Self::Constant(java::d2f(value)));
        };
        let coordinate = object
            .get("coordinate")
            .ok_or_else(|| DataError::invalid("spline: missing `coordinate`"))?;
        let node = builder.node(coordinate)?.id;
        let coordinate = coordinates
            .iter()
            .position(|c| *c == node)
            .unwrap_or_else(|| {
                coordinates.push(node);
                coordinates.len() - 1
            });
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
                    .map(java::d2f)
                    .ok_or_else(|| DataError::invalid(format!("spline point: missing `{key}`")))
            };
            locations.push(number("location")?);
            derivatives.push(number("derivative")?);
            values.push(Self::parse(
                builder,
                point
                    .get("value")
                    .ok_or_else(|| DataError::invalid("spline point: missing `value`"))?,
                coordinates,
            )?);
        }
        Ok(Self::Multipoint {
            coordinate,
            locations,
            values,
            derivatives,
        })
    }

    fn sample(&self, coordinate_value: &mut dyn FnMut(usize) -> f32) -> f32 {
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
        let input = coordinate_value(*coordinate);
        if input.is_nan() {
            return f32::NAN;
        }
        let last = locations.len() - 1;
        let mut extend = |i: usize| {
            let value = values[i].sample(coordinate_value);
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
            values[i1].sample(coordinate_value),
            values[i2].sample(coordinate_value),
        );
        let dx = x2 - x1;
        let dy = y2 - y1;
        let t = (input - x1) / dx;
        let a = derivatives[i1] * dx - dy;
        let b = -derivatives[i2] * dx + dy;
        lerp(t, y1, y2) + t * (1.0 - t) * lerp(t, a, b)
    }
}
