//! Where a player looks, as sides of a block, and the names of sides.

use orewyn_shared::world::behaviour::Side;

/// The horizontal sides, clockwise from north.
pub(crate) const HORIZONTAL: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];

/// The sides in the order of vanilla's `Direction` enum.
pub(crate) const ORDINAL: [Side; 6] = [
    Side::Down,
    Side::Up,
    Side::North,
    Side::South,
    Side::West,
    Side::East,
];

/// The yaw of a mob that looks the way a horizontal `facing` property names.
pub(crate) fn yaw_of(facing: &str) -> f32 {
    match facing {
        "west" => 90.0,
        "north" => 180.0,
        "east" => 270.0,
        _ => 0.0,
    }
}

/// The name of a side in a block property.
pub(crate) const fn name(side: Side) -> &'static str {
    match side {
        Side::Down => "down",
        Side::Up => "up",
        Side::North => "north",
        Side::South => "south",
        Side::West => "west",
        Side::East => "east",
    }
}

/// The side that a property value names; north for anything else.
pub(crate) fn parse(value: &str) -> Side {
    match value {
        "down" => Side::Down,
        "up" => Side::Up,
        "south" => Side::South,
        "west" => Side::West,
        "east" => Side::East,
        _ => Side::North,
    }
}

/// The next horizontal side clockwise, seen from above.
pub(crate) const fn clockwise(side: Side) -> Side {
    match side {
        Side::North => Side::East,
        Side::East => Side::South,
        Side::South => Side::West,
        Side::West => Side::North,
        other => other,
    }
}

pub(crate) const fn counter_clockwise(side: Side) -> Side {
    clockwise(side).opposite()
}

pub(crate) const fn vertical(side: Side) -> bool {
    matches!(side, Side::Down | Side::Up)
}

/// Whether two sides are on the same axis.
pub(crate) fn same_axis(a: Side, b: Side) -> bool {
    a == b || a == b.opposite()
}

/// The horizontal side a player with this yaw faces.
pub(crate) fn horizontal(yaw: f32) -> Side {
    let quarter = (f64::from(yaw) / 90.0 + 0.5).floor().rem_euclid(4.0);
    if quarter < 0.5 {
        Side::South
    } else if quarter < 1.5 {
        Side::West
    } else if quarter < 2.5 {
        Side::North
    } else {
        Side::East
    }
}

/// The six sides ordered by how much the look points at them, most first.
pub(crate) fn nearest(yaw: f32, pitch: f32) -> [Side; 6] {
    let (yaw, pitch) = (f64::from(yaw).to_radians(), f64::from(pitch).to_radians());
    let look = [
        -yaw.sin() * pitch.cos(),
        -pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    let pick = |v: f64, pos: Side, neg: Side| if v > 0.0 { (pos, v) } else { (neg, -v) };
    let mut axes = [
        pick(look[0], Side::East, Side::West),
        pick(look[1], Side::Up, Side::Down),
        pick(look[2], Side::South, Side::North),
    ];
    axes.sort_by(|a, b| b.1.total_cmp(&a.1));
    let [(a, _), (b, _), (c, _)] = axes;
    [a, b, c, c.opposite(), b.opposite(), a.opposite()]
}
