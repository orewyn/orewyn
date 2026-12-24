//! The rooms of one cell.

use super::super::grid::{DOWN, EAST, NORTH, Node, SOUTH, UP, WEST};
use super::super::painter::{BLACK, GRAY, LAMP, LIGHT, Op, Painter, SPONGE};
use super::upper_floor;
use crate::vanilla::worldgen::random::RandomSource;

const SIMPLE_ROOM_1: &[Op] = &[
    (LIGHT, [0, 1, 0, 2, 1, 2]),
    (LIGHT, [0, 3, 0, 2, 3, 2]),
    (GRAY, [0, 2, 0, 0, 2, 2]),
    (GRAY, [1, 2, 0, 2, 2, 0]),
    (LAMP, [1, 2, 1, 1, 2, 1]),
    (LIGHT, [5, 1, 0, 7, 1, 2]),
    (LIGHT, [5, 3, 0, 7, 3, 2]),
    (GRAY, [7, 2, 0, 7, 2, 2]),
    (GRAY, [5, 2, 0, 6, 2, 0]),
    (LAMP, [6, 2, 1, 6, 2, 1]),
    (LIGHT, [0, 1, 5, 2, 1, 7]),
    (LIGHT, [0, 3, 5, 2, 3, 7]),
    (GRAY, [0, 2, 5, 0, 2, 7]),
    (GRAY, [1, 2, 7, 2, 2, 7]),
    (LAMP, [1, 2, 6, 1, 2, 6]),
    (LIGHT, [5, 1, 5, 7, 1, 7]),
    (LIGHT, [5, 3, 5, 7, 3, 7]),
    (GRAY, [7, 2, 5, 7, 2, 7]),
    (GRAY, [5, 2, 7, 6, 2, 7]),
    (LAMP, [6, 2, 6, 6, 2, 6]),
];

const SIMPLE_ROOM_2: &[Op] = &[
    (LIGHT, [3, 3, 0, 4, 3, 1]),
    (GRAY, [3, 2, 0, 4, 2, 0]),
    (LIGHT, [3, 1, 0, 4, 1, 1]),
];

const SIMPLE_ROOM_3: &[Op] = &[
    (LIGHT, [3, 3, 6, 4, 3, 7]),
    (GRAY, [3, 2, 7, 4, 2, 7]),
    (LIGHT, [3, 1, 6, 4, 1, 7]),
];

const SIMPLE_ROOM_4: &[Op] = &[
    (LIGHT, [0, 3, 3, 1, 3, 4]),
    (GRAY, [0, 2, 3, 0, 2, 4]),
    (LIGHT, [0, 1, 3, 1, 1, 4]),
];

const SIMPLE_ROOM_5: &[Op] = &[
    (LIGHT, [6, 3, 3, 7, 3, 4]),
    (GRAY, [7, 2, 3, 7, 2, 4]),
    (LIGHT, [6, 1, 3, 7, 1, 4]),
];

const SIMPLE_ROOM_6: &[Op] = &[
    (LIGHT, [2, 1, 2, 2, 3, 2]),
    (LIGHT, [2, 1, 5, 2, 3, 5]),
    (LIGHT, [5, 1, 5, 5, 3, 5]),
    (LIGHT, [5, 1, 2, 5, 3, 2]),
    (LAMP, [2, 2, 2, 2, 2, 2]),
    (LAMP, [2, 2, 5, 2, 2, 5]),
    (LAMP, [5, 2, 5, 5, 2, 5]),
    (LAMP, [5, 2, 2, 5, 2, 2]),
    (LIGHT, [0, 1, 0, 1, 3, 0]),
    (LIGHT, [0, 1, 1, 0, 3, 1]),
    (LIGHT, [0, 1, 7, 1, 3, 7]),
    (LIGHT, [0, 1, 6, 0, 3, 6]),
    (LIGHT, [6, 1, 7, 7, 3, 7]),
    (LIGHT, [7, 1, 6, 7, 3, 6]),
    (LIGHT, [6, 1, 0, 7, 3, 0]),
    (LIGHT, [7, 1, 1, 7, 3, 1]),
    (GRAY, [1, 2, 0, 1, 2, 0]),
    (GRAY, [0, 2, 1, 0, 2, 1]),
    (GRAY, [1, 2, 7, 1, 2, 7]),
    (GRAY, [0, 2, 6, 0, 2, 6]),
    (GRAY, [6, 2, 7, 6, 2, 7]),
    (GRAY, [7, 2, 6, 7, 2, 6]),
    (GRAY, [6, 2, 0, 6, 2, 0]),
    (GRAY, [7, 2, 1, 7, 2, 1]),
];

const SIMPLE_ROOM_7: &[Op] = &[
    (LIGHT, [1, 3, 0, 6, 3, 0]),
    (GRAY, [1, 2, 0, 6, 2, 0]),
    (LIGHT, [1, 1, 0, 6, 1, 0]),
];

const SIMPLE_ROOM_8: &[Op] = &[
    (LIGHT, [1, 3, 7, 6, 3, 7]),
    (GRAY, [1, 2, 7, 6, 2, 7]),
    (LIGHT, [1, 1, 7, 6, 1, 7]),
];

const SIMPLE_ROOM_9: &[Op] = &[
    (LIGHT, [0, 3, 1, 0, 3, 6]),
    (GRAY, [0, 2, 1, 0, 2, 6]),
    (LIGHT, [0, 1, 1, 0, 1, 6]),
];

const SIMPLE_ROOM_10: &[Op] = &[
    (LIGHT, [7, 3, 1, 7, 3, 6]),
    (GRAY, [7, 2, 1, 7, 2, 6]),
    (LIGHT, [7, 1, 1, 7, 1, 6]),
];

const SIMPLE_ROOM_11: &[Op] = &[
    (LIGHT, [0, 1, 0, 0, 1, 7]),
    (LIGHT, [7, 1, 0, 7, 1, 7]),
    (LIGHT, [1, 1, 0, 6, 1, 0]),
    (LIGHT, [1, 1, 7, 6, 1, 7]),
    (BLACK, [0, 2, 0, 0, 2, 7]),
    (BLACK, [7, 2, 0, 7, 2, 7]),
    (BLACK, [1, 2, 0, 6, 2, 0]),
    (BLACK, [1, 2, 7, 6, 2, 7]),
    (LIGHT, [0, 3, 0, 0, 3, 7]),
    (LIGHT, [7, 3, 0, 7, 3, 7]),
    (LIGHT, [1, 3, 0, 6, 3, 0]),
    (LIGHT, [1, 3, 7, 6, 3, 7]),
    (BLACK, [0, 1, 3, 0, 2, 4]),
    (BLACK, [7, 1, 3, 7, 2, 4]),
    (BLACK, [3, 1, 0, 4, 2, 0]),
    (BLACK, [3, 1, 7, 4, 2, 7]),
];

const SIMPLE_ROOM_12: &[Op] = &[
    (LIGHT, [3, 1, 3, 4, 1, 4]),
    (GRAY, [3, 2, 3, 4, 2, 4]),
    (LIGHT, [3, 3, 3, 4, 3, 4]),
];

const SIMPLE_TOP_ROOM_1: &[Op] = &[
    (LIGHT, [0, 1, 0, 0, 1, 7]),
    (LIGHT, [7, 1, 0, 7, 1, 7]),
    (LIGHT, [1, 1, 0, 6, 1, 0]),
    (LIGHT, [1, 1, 7, 6, 1, 7]),
    (BLACK, [0, 2, 0, 0, 2, 7]),
    (BLACK, [7, 2, 0, 7, 2, 7]),
    (BLACK, [1, 2, 0, 6, 2, 0]),
    (BLACK, [1, 2, 7, 6, 2, 7]),
    (LIGHT, [0, 3, 0, 0, 3, 7]),
    (LIGHT, [7, 3, 0, 7, 3, 7]),
    (LIGHT, [1, 3, 0, 6, 3, 0]),
    (LIGHT, [1, 3, 7, 6, 3, 7]),
    (BLACK, [0, 1, 3, 0, 2, 4]),
    (BLACK, [7, 1, 3, 7, 2, 4]),
    (BLACK, [3, 1, 0, 4, 2, 0]),
    (BLACK, [3, 1, 7, 4, 2, 7]),
];

/// The first design: four lamps in the corners, with a wall where there is no door.
fn corners(p: &mut Painter<'_, '_>, cell: Node<'_>) {
    p.boxes(SIMPLE_ROOM_1);
    let sides: [(usize, [i32; 6], &[Op]); 4] = [
        (SOUTH, [3, 3, 0, 4, 3, 0], SIMPLE_ROOM_2),
        (NORTH, [3, 3, 7, 4, 3, 7], SIMPLE_ROOM_3),
        (WEST, [0, 3, 3, 0, 3, 4], SIMPLE_ROOM_4),
        (EAST, [7, 3, 3, 7, 3, 4], SIMPLE_ROOM_5),
    ];
    for (side, lintel, wall) in sides {
        if cell.open(side) {
            p.boxes(&[(LIGHT, lintel)]);
        } else {
            p.boxes(wall);
        }
    }
}

/// The second design: four pillars, with walls where there is no door.
fn pillars(p: &mut Painter<'_, '_>, cell: Node<'_>) {
    p.boxes(SIMPLE_ROOM_6);
    let walls = [
        (SOUTH, SIMPLE_ROOM_7),
        (NORTH, SIMPLE_ROOM_8),
        (WEST, SIMPLE_ROOM_9),
        (EAST, SIMPLE_ROOM_10),
    ];
    for (side, wall) in walls {
        if !cell.open(side) {
            p.boxes(wall);
        }
    }
}

pub(super) fn room(p: &mut Painter<'_, '_>, cell: Node<'_>, design: i32) {
    upper_floor(p, cell, (0, 0));
    if !cell.has(UP) {
        p.on_water(GRAY, [1, 4, 1], [6, 4, 6]);
    }
    let centre = design != 0
        && p.random().next_boolean()
        && !cell.open(DOWN)
        && !cell.open(UP)
        && cell.openings() > 1;
    match design {
        0 => corners(p, cell),
        1 => pillars(p, cell),
        _ => {
            p.boxes(SIMPLE_ROOM_11);
            p.doors(
                cell,
                &[
                    (SOUTH, [3, 1, 0], [4, 2, 0]),
                    (NORTH, [3, 1, 7], [4, 2, 7]),
                    (WEST, [0, 1, 3], [0, 2, 4]),
                    (EAST, [7, 1, 3], [7, 2, 4]),
                ],
            );
        }
    }
    if centre {
        p.boxes(SIMPLE_ROOM_12);
    }
}

/// The room with wet sponges hanging from its ceiling.
pub(super) fn top(p: &mut Painter<'_, '_>, cell: Node<'_>) {
    upper_floor(p, cell, (0, 0));
    if !cell.has(UP) {
        p.on_water(GRAY, [1, 4, 1], [6, 4, 6]);
    }
    for x in 1..=6 {
        for z in 1..=6 {
            if p.random().next_int_bounded(3) != 0 {
                let y = 2 + i32::from(p.random().next_int_bounded(4) != 0);
                p.fill(SPONGE, [x, y, z], [x, 3, z]);
            }
        }
    }
    p.boxes(SIMPLE_TOP_ROOM_1);
    p.doors(cell, &[(SOUTH, [3, 1, 0], [4, 2, 0])]);
}
