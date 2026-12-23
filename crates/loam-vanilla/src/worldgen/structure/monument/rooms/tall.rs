//! The rooms of two floors that are one cell deep.

use super::super::grid::{EAST, NORTH, Node, SOUTH, UP, WEST};
use super::super::painter::{GRAY, LAMP, LIGHT, Op, Painter};
use super::upper_floor;

const DOUBLE_Y_ROOM_1: &[Op] = &[
    (LIGHT, [0, 4, 0, 0, 4, 7]),
    (LIGHT, [7, 4, 0, 7, 4, 7]),
    (LIGHT, [1, 4, 0, 6, 4, 0]),
    (LIGHT, [1, 4, 7, 6, 4, 7]),
    (LIGHT, [2, 4, 1, 2, 4, 2]),
    (LIGHT, [1, 4, 2, 1, 4, 2]),
    (LIGHT, [5, 4, 1, 5, 4, 2]),
    (LIGHT, [6, 4, 2, 6, 4, 2]),
    (LIGHT, [2, 4, 5, 2, 4, 6]),
    (LIGHT, [1, 4, 5, 1, 4, 5]),
    (LIGHT, [5, 4, 5, 5, 4, 6]),
    (LIGHT, [6, 4, 5, 6, 4, 5]),
];

const DOUBLE_X_Y_ROOM_1: &[Op] = &[
    (LIGHT, [2, 1, 3, 2, 7, 4]),
    (LIGHT, [3, 1, 2, 4, 7, 2]),
    (LIGHT, [3, 1, 5, 4, 7, 5]),
    (LIGHT, [13, 1, 3, 13, 7, 4]),
    (LIGHT, [11, 1, 2, 12, 7, 2]),
    (LIGHT, [11, 1, 5, 12, 7, 5]),
    (LIGHT, [5, 1, 3, 5, 3, 4]),
    (LIGHT, [10, 1, 3, 10, 3, 4]),
    (LIGHT, [5, 7, 2, 10, 7, 5]),
    (LIGHT, [5, 5, 2, 5, 7, 2]),
    (LIGHT, [10, 5, 2, 10, 7, 2]),
    (LIGHT, [5, 5, 5, 5, 7, 5]),
    (LIGHT, [10, 5, 5, 10, 7, 5]),
    (LIGHT, [6, 6, 2, 6, 6, 2]),
    (LIGHT, [9, 6, 2, 9, 6, 2]),
    (LIGHT, [6, 6, 5, 6, 6, 5]),
    (LIGHT, [9, 6, 5, 9, 6, 5]),
    (LIGHT, [5, 4, 3, 6, 4, 4]),
    (LIGHT, [9, 4, 3, 10, 4, 4]),
    (LAMP, [5, 4, 2, 5, 4, 2]),
    (LAMP, [5, 4, 5, 5, 4, 5]),
    (LAMP, [10, 4, 2, 10, 4, 2]),
    (LAMP, [10, 4, 5, 10, 4, 5]),
];

/// One wall of a tall room on one floor: a doorway where `open`, else solid with a band.
/// `wall` maps a place along the wall and a height to a position.
fn wall(p: &mut Painter<'_, '_>, open: bool, y: i32, wall: impl Fn(i32, i32) -> [i32; 3]) {
    if open {
        p.fill(LIGHT, wall(2, y), wall(2, y + 2));
        p.fill(LIGHT, wall(5, y), wall(5, y + 2));
        p.fill(LIGHT, wall(3, y + 2), wall(4, y + 2));
    } else {
        p.fill(LIGHT, wall(0, y), wall(7, y + 2));
        p.fill(GRAY, wall(0, y + 1), wall(7, y + 1));
    }
}

pub(super) fn y(p: &mut Painter<'_, '_>, cell: Node<'_>) {
    upper_floor(p, cell, (0, 0));
    let above = cell.to(UP);
    if !above.has(UP) {
        p.on_water(GRAY, [1, 8, 1], [6, 8, 6]);
    }
    p.boxes(DOUBLE_Y_ROOM_1);
    for (y, floor) in [(1, cell), (5, above)] {
        wall(p, floor.open(SOUTH), y, |along, y| [along, y, 0]);
        wall(p, floor.open(NORTH), y, |along, y| [along, y, 7]);
        wall(p, floor.open(WEST), y, |along, y| [0, y, along]);
        wall(p, floor.open(EAST), y, |along, y| [7, y, along]);
    }
}

pub(super) fn xy(p: &mut Painter<'_, '_>, west: Node<'_>) {
    let east = west.to(EAST);
    let (west_up, east_up) = (west.to(UP), east.to(UP));
    if west.id >= 25 {
        p.floor((8, 0), east);
    }
    upper_floor(p, west, (0, 0));
    if !west_up.has(UP) {
        p.on_water(GRAY, [1, 8, 1], [7, 8, 6]);
    }
    if !east_up.has(UP) {
        p.on_water(GRAY, [8, 8, 1], [14, 8, 6]);
    }
    for y in 1..=7 {
        let block = if y == 2 || y == 6 { GRAY } else { LIGHT };
        p.fill(block, [0, y, 0], [0, y, 7]);
        p.fill(block, [15, y, 0], [15, y, 7]);
        p.fill(block, [1, y, 0], [15, y, 0]);
        p.fill(block, [1, y, 7], [14, y, 7]);
    }
    p.boxes(DOUBLE_X_Y_ROOM_1);
    for (y, west, east) in [(1, west, east), (5, west_up, east_up)] {
        p.doors(
            west,
            &[
                (SOUTH, [3, y, 0], [4, y + 1, 0]),
                (NORTH, [3, y, 7], [4, y + 1, 7]),
                (WEST, [0, y, 3], [0, y + 1, 4]),
            ],
        );
        p.doors(
            east,
            &[
                (SOUTH, [11, y, 0], [12, y + 1, 0]),
                (NORTH, [11, y, 7], [12, y + 1, 7]),
                (EAST, [15, y, 3], [15, y + 1, 4]),
            ],
        );
    }
}
