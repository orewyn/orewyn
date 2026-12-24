//! `Climate.Parameter`, `ParameterPoint` and `TargetPoint`: climate values as integers
//! of ten-thousandths.

use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::math::java;

/// `Climate.quantizeCoord`: `(long) (coord * 10000.0F)`.
#[must_use]
pub fn quantize(coord: f32) -> i64 {
    java::f2l(coord * 10000.0_f32)
}

/// `Climate.Parameter`: a closed interval of quantized values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parameter {
    /// The lower end.
    pub min: i64,
    /// The upper end.
    pub max: i64,
}

impl Parameter {
    /// `distance(target)`: 0 inside the interval, else the distance to its nearest end
    /// (one more above the interval, as vanilla has it).
    #[must_use]
    pub fn distance(self, target: i64) -> i64 {
        let above = target - self.max + 1;
        let below = self.min - target;
        if above > 0 { above } else { below.max(0) }
    }

    /// `span(other)`: the smallest interval that holds both.
    #[must_use]
    pub fn span(self, other: Option<Parameter>) -> Parameter {
        other.map_or(self, |o| Parameter {
            min: self.min.min(o.min),
            max: self.max.max(o.max),
        })
    }
}

/// `Climate.ParameterPoint`: the six climate intervals and the offset, as the seven
/// dimensions of the search tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParameterPoint {
    /// Temperature, humidity, continentalness, erosion, depth, weirdness, offset.
    pub space: [Parameter; 7],
}

/// `Climate.TargetPoint`: the quantized climate at a position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetPoint {
    /// Temperature, humidity, continentalness, erosion, depth, weirdness.
    pub values: [i64; 6],
}

impl TargetPoint {
    /// `Climate.target(...)`: quantizes the six sampled floats.
    #[must_use]
    pub fn from_floats(values: [f32; 6]) -> Self {
        Self {
            values: values.map(quantize),
        }
    }

    /// `toParameterArray()`: the six values and a zero offset.
    pub(super) fn array(self) -> [i64; 7] {
        let v = self.values;
        [v[0], v[1], v[2], v[3], v[4], v[5], 0]
    }
}

fn float(v: &serde_json::Value, what: &str) -> Result<f32, DataError> {
    v.as_f64()
        .map(java::d2f)
        .ok_or_else(|| DataError::invalid(format!("biome parameters: bad {what}")))
}

fn interval(v: &serde_json::Value, what: &str) -> Result<Parameter, DataError> {
    match v {
        serde_json::Value::Array(a) if a.len() == 2 => Ok(Parameter {
            min: quantize(float(&a[0], what)?),
            max: quantize(float(&a[1], what)?),
        }),
        other => {
            let p = quantize(float(other, what)?);
            Ok(Parameter { min: p, max: p })
        }
    }
}

impl ParameterPoint {
    /// Reads the `parameters` object of an entry of the biome parameter report.
    ///
    /// # Errors
    /// When a field is missing or is not a number or an interval.
    pub fn from_json(json: &serde_json::Value) -> Result<Self, DataError> {
        let get = |key: &str| {
            json.get(key)
                .ok_or_else(|| DataError::invalid(format!("biome parameters: missing `{key}`")))
        };
        let offset = quantize(float(get("offset")?, "offset")?);
        Ok(Self {
            space: [
                interval(get("temperature")?, "temperature")?,
                interval(get("humidity")?, "humidity")?,
                interval(get("continentalness")?, "continentalness")?,
                interval(get("erosion")?, "erosion")?,
                interval(get("depth")?, "depth")?,
                interval(get("weirdness")?, "weirdness")?,
                Parameter {
                    min: offset,
                    max: offset,
                },
            ],
        })
    }
}
