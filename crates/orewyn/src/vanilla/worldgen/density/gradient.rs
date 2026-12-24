//! `GradientFunction`: a value that changes along one axis.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::interval::Interval;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::state::Anchors;
use crate::vanilla::worldgen::volume::Volume;

/// How the gradient continues outside its coordinates.
#[derive(Clone, Copy, Debug)]
pub enum Tiling {
    /// Stays at the end values.
    ClampToEdge,
    /// Starts again at each period.
    Repeat,
    /// Runs back and forth.
    MirroredRepeat,
}

/// A compiled gradient.
#[derive(Clone, Copy, Debug)]
pub struct Gradient {
    axis: u8,
    tiling: Tiling,
    from: i32,
    min: i32,
    max: i32,
    range: i32,
    from_value: f32,
    factor: f32,
}

fn coordinate(v: &Value, anchors: Anchors) -> Result<i32, DataError> {
    let bad = || DataError::invalid("gradient: bad coordinate");
    if let Some(n) = v.as_i64() {
        return i32::try_from(n).map_err(|_| bad());
    }
    let object = v.as_object().ok_or_else(bad)?;
    let (key, offset) = object.iter().next().ok_or_else(bad)?;
    let offset = offset
        .as_i64()
        .and_then(|o| i32::try_from(o).ok())
        .ok_or_else(bad)?;
    match key.as_str() {
        "absolute" => Ok(offset),
        "above_bottom" => Ok(anchors.min_y + offset),
        "below_top" => Ok(anchors.min_y + anchors.height - 1 - offset),
        "relative_to_sea_level" => Ok(anchors.sea_level + offset),
        _ => Err(bad()),
    }
}

impl Gradient {
    /// The range over the box `cell`. A gradient that does not tile is monotonic, so its
    /// ends bound it.
    pub(super) fn bounds(&self, cell: &Volume) -> Interval {
        if !matches!(self.tiling, Tiling::ClampToEdge) {
            return Interval::ALL;
        }
        let at = |x: usize, y: usize, z: usize| {
            Interval::point(self.sample(cell.block_x(x), cell.block_y(y), cell.block_z(z)))
        };
        at(0, 0, 0).union(at(cell.size_x - 1, cell.size_y - 1, cell.size_z - 1))
    }

    pub(super) fn varies_along_y(&self) -> bool {
        self.axis == 1
    }

    /// Reads a `gradient` function.
    pub(super) fn parse(v: &Value, anchors: Anchors) -> Result<Self, DataError> {
        let get = |key: &str| {
            v.get(key)
                .ok_or_else(|| DataError::invalid(format!("gradient: missing `{key}`")))
        };
        let axis = match get("axis")?.as_str() {
            Some("x") => 0,
            Some("y") => 1,
            Some("z") => 2,
            _ => return Err(DataError::invalid("gradient: bad axis")),
        };
        let tiling = match v.get("tiling").and_then(Value::as_str) {
            None | Some("clamp_to_edge") => Tiling::ClampToEdge,
            Some("repeat") => Tiling::Repeat,
            Some("mirrored_repeat") => Tiling::MirroredRepeat,
            Some(other) => {
                return Err(DataError::invalid(format!(
                    "gradient: unknown tiling `{other}`"
                )));
            }
        };
        let value = |key: &str| {
            get(key)?
                .as_f64()
                .map(java::d2f)
                .ok_or_else(|| DataError::invalid(format!("gradient: bad `{key}`")))
        };
        let from = coordinate(get("from_coordinate")?, anchors)?;
        let mut to = coordinate(get("to_coordinate")?, anchors)?;
        if from == to {
            to = from + 1;
        }
        let range = to - from;
        let (from_value, to_value) = (value("from_value")?, value("to_value")?);
        Ok(Self {
            axis,
            tiling,
            from,
            min: from.min(to),
            max: from.max(to),
            range,
            from_value,
            factor: (to_value - from_value) / java::i2f(range),
        })
    }

    /// The value at a block position.
    pub(super) fn sample(&self, x: i32, y: i32, z: i32) -> f32 {
        let c = [x, y, z][usize::from(self.axis)];
        match self.tiling {
            Tiling::ClampToEdge => {
                let relative = c.clamp(self.min, self.max) - self.from;
                self.from_value + java::i2f(relative) * self.factor
            }
            Tiling::Repeat => {
                self.from_value + java::i2f((c - self.from).rem_euclid(self.range)) * self.factor
            }
            Tiling::MirroredRepeat => {
                let relative = c - self.from;
                let tile = relative.div_euclid(self.range);
                let local = relative - tile * self.range;
                if tile & 1 == 0 {
                    self.from_value + java::i2f(local) * self.factor
                } else {
                    self.from_value + java::i2f(self.range - local) * self.factor
                }
            }
        }
    }
}
