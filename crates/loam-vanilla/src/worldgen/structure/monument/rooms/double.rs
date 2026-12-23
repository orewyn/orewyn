//! The flat rooms of two cells.

use super::super::grid::{EAST, NORTH, Node, SOUTH, UP, WEST};
use super::super::painter::{GRAY, LAMP, LIGHT, Op, Painter};
use super::upper_floor;

const DOUBLE_X_ROOM_1: &[Op] = &[
    (LIGHT, [0, 3, 0, 0, 3, 7]),
    (LIGHT, [15, 3, 0, 15, 3, 7]),
    (LIGHT, [1, 3, 0, 15, 3, 0]),
    (LIGHT, [1, 3, 7, 14, 3, 7]),
    (GRAY, [0, 2, 0, 0, 2, 7]),
    (GRAY, [15, 2, 0, 15, 2, 7]),
    (GRAY, [1, 2, 0, 15, 2, 0]),
    (GRAY, [1, 2, 7, 14, 2, 7]),
    (LIGHT, [0, 1, 0, 0, 1, 7]),
    (LIGHT, [15, 1, 0, 15, 1, 7]),
    (LIGHT, [1, 1, 0, 15, 1, 0]),
    (LIGHT, [1, 1, 7, 14, 1, 7]),
    (LIGHT, [5, 1, 0, 10, 1, 4]),
    (GRAY, [6, 2, 0, 9, 2, 3]),
    (LIGHT, [5, 3, 0, 10, 3, 4]),
    (LAMP, [6, 2, 3, 6, 2, 3]),
    (LAMP, [9, 2, 3, 9, 2, 3]),
];

const DOUBLE_Z_ROOM_1: &[Op] = &[
    (LIGHT, [0, 3, 0, 0, 3, 15]),
    (LIGHT, [7, 3, 0, 7, 3, 15]),
    (LIGHT, [1, 3, 0, 7, 3, 0]),
    (LIGHT, [1, 3, 15, 6, 3, 15]),
    (GRAY, [0, 2, 0, 0, 2, 15]),
    (GRAY, [7, 2, 0, 7, 2, 15]),
    (GRAY, [1, 2, 0, 7, 2, 0]),
    (GRAY, [1, 2, 15, 6, 2, 15]),
    (LIGHT, [0, 1, 0, 0, 1, 15]),
    (LIGHT, [7, 1, 0, 7, 1, 15]),
    (LIGHT, [1, 1, 0, 7, 1, 0]),
    (LIGHT, [1, 1, 15, 6, 1, 15]),
    (LIGHT, [1, 1, 1, 1, 1, 2]),
    (LIGHT, [6, 1, 1, 6, 1, 2]),
    (LIGHT, [1, 3, 1, 1, 3, 2]),
    (LIGHT, [6, 3, 1, 6, 3, 2]),
    (LIGHT, [1, 1, 13, 1, 1, 14]),
    (LIGHT, [6, 1, 13, 6, 1, 14]),
    (LIGHT, [1, 3, 13, 1, 3, 14]),
    (LIGHT, [6, 3, 13, 6, 3, 14]),
    (LIGHT, [2, 1, 6, 2, 3, 6]),
    (LIGHT, [5, 1, 6, 5, 3, 6]),
    (LIGHT, [2, 1, 9, 2, 3, 9]),
    (LIGHT, [5, 1, 9, 5, 3, 9]),
    (LIGHT, [3, 2, 6, 4, 2, 6]),
    (LIGHT, [3, 2, 9, 4, 2, 9]),
    (LIGHT, [2, 2, 7, 2, 2, 8]),
    (LIGHT, [5, 2, 7, 5, 2, 8]),
    (LAMP, [2, 2, 5, 2, 2, 5]),
    (LAMP, [5, 2, 5, 5, 2, 5]),
    (LAMP, [2, 2, 10, 2, 2, 10]),
    (LAMP, [5, 2, 10, 5, 2, 10]),
    (LIGHT, [2, 3, 5, 2, 3, 5]),
    (LIGHT, [5, 3, 5, 5, 3, 5]),
    (LIGHT, [2, 3, 10, 2, 3, 10]),
    (LIGHT, [5, 3, 10, 5, 3, 10]),
];

pub(super) fn x(p: &mut Painter<'_, '_>, west: Node<'_>) {
    let east = west.to(EAST);
    if west.id >= 25 {
        p.floor((8, 0), east);
    }
    upper_floor(p, west, (0, 0));
    if !west.has(UP) {
        p.on_water(GRAY, [1, 4, 1], [7, 4, 6]);
    }
    if !east.has(UP) {
        p.on_water(GRAY, [8, 4, 1], [14, 4, 6]);
    }
    p.boxes(DOUBLE_X_ROOM_1);
    p.doors(
        west,
        &[
            (SOUTH, [3, 1, 0], [4, 2, 0]),
            (NORTH, [3, 1, 7], [4, 2, 7]),
            (WEST, [0, 1, 3], [0, 2, 4]),
        ],
    );
    p.doors(
        east,
        &[
            (SOUTH, [11, 1, 0], [12, 2, 0]),
            (NORTH, [11, 1, 7], [12, 2, 7]),
            (EAST, [15, 1, 3], [15, 2, 4]),
        ],
    );
}

pub(super) fn z(p: &mut Painter<'_, '_>, south: Node<'_>) {
    let north = south.to(NORTH);
    if south.id >= 25 {
        p.floor((0, 8), north);
    }
    upper_floor(p, south, (0, 0));
    if !south.has(UP) {
        p.on_water(GRAY, [1, 4, 1], [6, 4, 7]);
    }
    if !north.has(UP) {
        p.on_water(GRAY, [1, 4, 8], [6, 4, 14]);
    }
    p.boxes(DOUBLE_Z_ROOM_1);
    p.doors(
        south,
        &[
            (SOUTH, [3, 1, 0], [4, 2, 0]),
            (EAST, [7, 1, 3], [7, 2, 4]),
            (WEST, [0, 1, 3], [0, 2, 4]),
        ],
    );
    p.doors(
        north,
        &[
            (NORTH, [3, 1, 15], [4, 2, 15]),
            (WEST, [0, 1, 11], [0, 2, 12]),
            (EAST, [7, 1, 11], [7, 2, 12]),
        ],
    );
}
