//! The room of two floors and two cells in z.

use super::super::grid::{EAST, NORTH, Node, SOUTH, UP, WEST};
use super::super::painter::{BLACK, GRAY, LAMP, LIGHT, Op, Painter};
use super::upper_floor;

const DOUBLE_Y_Z_ROOM_1: &[Op] = &[
    (LIGHT, [5, 4, 2, 6, 4, 5]),
    (LIGHT, [6, 1, 2, 6, 3, 2]),
    (LIGHT, [6, 1, 5, 6, 3, 5]),
];

const DOUBLE_Y_Z_ROOM_2: &[Op] = &[
    (LIGHT, [1, 4, 2, 2, 4, 5]),
    (LIGHT, [1, 1, 2, 1, 3, 2]),
    (LIGHT, [1, 1, 5, 1, 3, 5]),
];

const DOUBLE_Y_Z_ROOM_3: &[Op] = &[
    (LIGHT, [1, 4, 10, 2, 4, 13]),
    (LIGHT, [1, 1, 10, 1, 3, 10]),
    (LIGHT, [1, 1, 13, 1, 3, 13]),
];

const DOUBLE_Y_Z_ROOM_4: &[Op] = &[
    (LIGHT, [5, 4, 10, 6, 4, 13]),
    (LIGHT, [6, 1, 10, 6, 3, 10]),
    (LIGHT, [6, 1, 13, 6, 3, 13]),
];

/// The outer walls and the middle pillar.
fn walls(p: &mut Painter<'_, '_>) {
    for y in 1..=7 {
        let block = if y == 2 || y == 6 { GRAY } else { LIGHT };
        p.fill(block, [0, y, 0], [0, y, 15]);
        p.fill(block, [7, y, 0], [7, y, 15]);
        p.fill(block, [1, y, 0], [6, y, 0]);
        p.fill(block, [1, y, 15], [6, y, 15]);
    }
    for y in 1..=7 {
        let block = if y == 2 || y == 6 { LAMP } else { BLACK };
        p.fill(block, [3, y, 7], [4, y, 8]);
    }
}

/// An upper door with the ledge behind it.
fn ledge(p: &mut Painter<'_, '_>, open: bool, from: [i32; 3], ledge: &[Op]) {
    if open {
        p.water(from, [from[0], 6, from[2] + 1]);
        p.boxes(ledge);
    }
}

pub(super) fn yz(p: &mut Painter<'_, '_>, south: Node<'_>) {
    let north = south.to(NORTH);
    let (north_up, south_up) = (north.to(UP), south.to(UP));
    if south.id >= 25 {
        p.floor((0, 8), north);
    }
    upper_floor(p, south, (0, 0));
    if !south_up.has(UP) {
        p.on_water(GRAY, [1, 8, 1], [6, 8, 7]);
    }
    if !north_up.has(UP) {
        p.on_water(GRAY, [1, 8, 8], [6, 8, 14]);
    }
    walls(p);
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
    p.doors(south_up, &[(SOUTH, [3, 5, 0], [4, 6, 0])]);
    ledge(p, south_up.open(EAST), [7, 5, 3], DOUBLE_Y_Z_ROOM_1);
    ledge(p, south_up.open(WEST), [0, 5, 3], DOUBLE_Y_Z_ROOM_2);
    p.doors(north_up, &[(NORTH, [3, 5, 15], [4, 6, 15])]);
    ledge(p, north_up.open(WEST), [0, 5, 11], DOUBLE_Y_Z_ROOM_3);
    ledge(p, north_up.open(EAST), [7, 5, 11], DOUBLE_Y_Z_ROOM_4);
}
