//! `BlockState.rotate` and `BlockState.mirror`. Vanilla writes them block class by block
//! class; the classes agree property by property, so they are written once here.

use super::registry::{State, StateRegistry};
use crate::vanilla::worldgen::structure::{Direction, Mirror, Rotation};

/// The connection properties, clockwise from north.
const SIDES: [&str; 4] = ["north", "east", "south", "west"];

/// How many steps of a 16 step `rotation` property a quarter turn is.
const QUARTER: u32 = 4;

impl StateRegistry {
    /// The state turned about the Y axis.
    #[must_use]
    pub fn rotate(&self, state: State, rotation: Rotation) -> State {
        if rotation == Rotation::None {
            return state;
        }
        let quarters = match rotation {
            Rotation::None => 0,
            Rotation::Clockwise90 => 1,
            Rotation::Clockwise180 => 2,
            Rotation::Counterclockwise90 => 3,
        };
        let mut out = state;
        if let Some(facing) = self.get(state, "facing") {
            out = self.with(out, "facing", turned(rotation, facing));
        }
        if let Some((front, top)) = self
            .get(state, "orientation")
            .and_then(|v| v.split_once('_'))
        {
            out = self.with(
                out,
                "orientation",
                &format!("{}_{}", turned(rotation, front), turned(rotation, top)),
            );
        }
        if quarters % 2 == 1 {
            match self.get(state, "axis") {
                Some("x") => out = self.with(out, "axis", "z"),
                Some("z") => out = self.with(out, "axis", "x"),
                _ => {}
            }
        }
        if let Some(step) = self
            .get(state, "rotation")
            .and_then(|v| v.parse::<u32>().ok())
        {
            out = self.with(
                out,
                "rotation",
                &((step + quarters * QUARTER) % 16).to_string(),
            );
        }
        for (i, side) in SIDES.iter().enumerate() {
            if let Some(value) = self.get(state, side) {
                out = self.with(out, SIDES[(i + quarters as usize) % 4], value);
            }
        }
        if let Some(shape) = self.get(state, "shape").and_then(rail) {
            let [a, b] = shape.map(|d| rotation.turn(d));
            out = self.with(
                out,
                "shape",
                &rail_name(shape_is_slope(self.get(state, "shape")), a, b),
            );
        }
        out
    }

    /// The state flipped.
    #[must_use]
    pub fn mirror(&self, state: State, mirror: Mirror) -> State {
        if mirror == Mirror::None {
            return state;
        }
        // Stairs and doors turn with the flip, and change a second property.
        if let (Some(facing), Some(shape)) = (self.get(state, "facing"), self.get(state, "shape")) {
            return self.mirror_stairs(state, mirror, facing, shape);
        }
        let mut out = state;
        if let Some(facing) = self.get(state, "facing") {
            out = self.with(out, "facing", flipped(mirror, facing));
        }
        if let Some(hinge) = self.get(state, "hinge") {
            let other = if hinge == "left" { "right" } else { "left" };
            out = self.with(out, "hinge", other);
        }
        if let Some((front, top)) = self
            .get(state, "orientation")
            .and_then(|v| v.split_once('_'))
        {
            out = self.with(
                out,
                "orientation",
                &format!("{}_{}", flipped(mirror, front), flipped(mirror, top)),
            );
        }
        if let Some(step) = self
            .get(state, "rotation")
            .and_then(|v| v.parse::<i32>().ok())
        {
            out = self.with(out, "rotation", &mirror_step(mirror, step).to_string());
        }
        for side in SIDES {
            if let Some(value) = self.get(state, side) {
                out = self.with(out, flipped(mirror, side), value);
            }
        }
        if let Some(shape) = self.get(state, "shape").and_then(rail) {
            let [a, b] = shape.map(|d| mirror.turn(d));
            out = self.with(
                out,
                "shape",
                &rail_name(shape_is_slope(self.get(state, "shape")), a, b),
            );
        }
        out
    }

    /// `StairBlock.mirror`: only stairs that face along the flipped axis change.
    fn mirror_stairs(&self, state: State, mirror: Mirror, facing: &str, shape: &str) -> State {
        if !Direction::parse(facing).is_some_and(|d| mirror.flips(d)) {
            return state;
        }
        // Vanilla keeps the inner shapes of a `front_back` flip.
        let keeps_inner = mirror == Mirror::FrontBack;
        let shape = match shape {
            "outer_left" => "outer_right",
            "outer_right" => "outer_left",
            "inner_left" if !keeps_inner => "inner_right",
            "inner_right" if !keeps_inner => "inner_left",
            other => other,
        };
        self.with(self.rotate(state, Rotation::Clockwise180), "shape", shape)
    }
}

/// The direction named `value`, turned; any other value as it is.
fn turned(rotation: Rotation, value: &str) -> &str {
    Direction::parse(value).map_or(value, |d| rotation.turn(d).name())
}

/// The direction named `value`, flipped; any other value as it is.
fn flipped(mirror: Mirror, value: &str) -> &str {
    Direction::parse(value).map_or(value, |d| mirror.turn(d).name())
}

/// `Mirror.mirror(rotation, 16)`.
fn mirror_step(mirror: Mirror, step: i32) -> i32 {
    let centred = if step > 8 { step - 16 } else { step };
    match mirror {
        Mirror::None => step,
        Mirror::FrontBack => (16 - centred) % 16,
        Mirror::LeftRight => (8 - centred + 16) % 16,
    }
}

/// The two ends of a rail shape; a slope is its high end twice.
fn rail(shape: &str) -> Option<[Direction; 2]> {
    let (first, second) = shape.split_once('_')?;
    let second = Direction::parse(second)?;
    if first == "ascending" {
        return Some([second, second]);
    }
    Some([Direction::parse(first)?, second])
}

fn shape_is_slope(shape: Option<&str>) -> bool {
    shape.is_some_and(|s| s.starts_with("ascending"))
}

/// The name of the rail with ends `a` and `b`: straight rails are `north_south` and
/// `east_west`, and curves name north or south first.
fn rail_name(slope: bool, a: Direction, b: Direction) -> String {
    if slope {
        return format!("ascending_{}", a.name());
    }
    let along_z = |d: Direction| matches!(d, Direction::North | Direction::South);
    let (first, second) = match (along_z(a), along_z(b)) {
        (true, true) => (Direction::North, Direction::South),
        (false, false) => (Direction::East, Direction::West),
        (true, false) => (a, b),
        (false, true) => (b, a),
    };
    format!("{}_{}", first.name(), second.name())
}

#[cfg(test)]
mod tests;
