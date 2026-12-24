//! Sides of the level and directions of the engine.

use orewyn_shared::world::behaviour::Side;

use crate::vanilla::redstone::Direction;

/// The engine's direction for a side.
pub(super) fn direction(side: Side) -> Direction {
    match side {
        Side::Down => Direction::Down,
        Side::Up => Direction::Up,
        Side::North => Direction::North,
        Side::South => Direction::South,
        Side::West => Direction::West,
        Side::East => Direction::East,
    }
}

/// The side for a direction of the engine.
pub(super) fn side(dir: Direction) -> Side {
    match dir {
        Direction::Down => Side::Down,
        Direction::Up => Side::Up,
        Direction::North => Side::North,
        Direction::South => Side::South,
        Direction::West => Side::West,
        Direction::East => Side::East,
    }
}

/// The horizontal direction that a player with `yaw` degrees looks in.
pub(super) fn facing(yaw: f32) -> Direction {
    let yaw = yaw.rem_euclid(360.0);
    if (45.0..135.0).contains(&yaw) {
        Direction::West
    } else if (135.0..225.0).contains(&yaw) {
        Direction::North
    } else if (225.0..315.0).contains(&yaw) {
        Direction::East
    } else {
        Direction::South
    }
}
