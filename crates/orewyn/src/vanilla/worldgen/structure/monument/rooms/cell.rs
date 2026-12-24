//! The entry room, the core room and the penthouse.

use super::super::grid::{EAST, NORTH, Node, WEST};
use super::super::painter::{BLACK, GOLD, GRAY, LAMP, LIGHT, Op, Painter};

const ENTRY_ROOM_1: &[Op] = &[
    (LIGHT, [0, 3, 0, 2, 3, 7]),
    (LIGHT, [5, 3, 0, 7, 3, 7]),
    (LIGHT, [0, 2, 0, 1, 2, 7]),
    (LIGHT, [6, 2, 0, 7, 2, 7]),
    (LIGHT, [0, 1, 0, 0, 1, 7]),
    (LIGHT, [7, 1, 0, 7, 1, 7]),
    (LIGHT, [0, 1, 7, 7, 3, 7]),
    (LIGHT, [1, 1, 0, 2, 3, 0]),
    (LIGHT, [5, 1, 0, 6, 3, 0]),
];

const CORE_ROOM_1: &[Op] = &[
    (LIGHT, [5, 1, 6, 5, 2, 6]),
    (LIGHT, [5, 1, 9, 5, 2, 9]),
    (LIGHT, [10, 1, 6, 10, 2, 6]),
    (LIGHT, [10, 1, 9, 10, 2, 9]),
    (LIGHT, [6, 1, 5, 6, 2, 5]),
    (LIGHT, [9, 1, 5, 9, 2, 5]),
    (LIGHT, [6, 1, 10, 6, 2, 10]),
    (LIGHT, [9, 1, 10, 9, 2, 10]),
    (LIGHT, [5, 2, 5, 5, 6, 5]),
    (LIGHT, [5, 2, 10, 5, 6, 10]),
    (LIGHT, [10, 2, 5, 10, 6, 5]),
    (LIGHT, [10, 2, 10, 10, 6, 10]),
    (LIGHT, [5, 7, 1, 5, 7, 6]),
    (LIGHT, [10, 7, 1, 10, 7, 6]),
    (LIGHT, [5, 7, 9, 5, 7, 14]),
    (LIGHT, [10, 7, 9, 10, 7, 14]),
    (LIGHT, [1, 7, 5, 6, 7, 5]),
    (LIGHT, [1, 7, 10, 6, 7, 10]),
    (LIGHT, [9, 7, 5, 14, 7, 5]),
    (LIGHT, [9, 7, 10, 14, 7, 10]),
    (LIGHT, [2, 1, 2, 2, 1, 3]),
    (LIGHT, [3, 1, 2, 3, 1, 2]),
    (LIGHT, [13, 1, 2, 13, 1, 3]),
    (LIGHT, [12, 1, 2, 12, 1, 2]),
    (LIGHT, [2, 1, 12, 2, 1, 13]),
    (LIGHT, [3, 1, 13, 3, 1, 13]),
    (LIGHT, [13, 1, 12, 13, 1, 13]),
    (LIGHT, [12, 1, 13, 12, 1, 13]),
];

const PENTHOUSE_1: &[Op] = &[
    (LIGHT, [2, -1, 2, 11, -1, 11]),
    (GRAY, [0, -1, 0, 1, -1, 11]),
    (GRAY, [12, -1, 0, 13, -1, 11]),
    (GRAY, [2, -1, 0, 11, -1, 1]),
    (GRAY, [2, -1, 12, 11, -1, 13]),
    (LIGHT, [0, 0, 0, 0, 0, 13]),
    (LIGHT, [13, 0, 0, 13, 0, 13]),
    (LIGHT, [1, 0, 0, 12, 0, 0]),
    (LIGHT, [1, 0, 13, 12, 0, 13]),
];

const PENTHOUSE_2: &[Op] = &[
    (LIGHT, [2, 0, 3, 4, 0, 9]),
    (LIGHT, [9, 0, 3, 11, 0, 9]),
    (LIGHT, [4, 0, 9, 9, 0, 11]),
    (LIGHT, [5, 0, 8, 5, 0, 8]),
    (LIGHT, [8, 0, 8, 8, 0, 8]),
    (LIGHT, [10, 0, 10, 10, 0, 10]),
    (LIGHT, [3, 0, 10, 3, 0, 10]),
    (BLACK, [3, 0, 3, 3, 0, 7]),
    (BLACK, [10, 0, 3, 10, 0, 7]),
    (BLACK, [6, 0, 10, 7, 0, 10]),
];

const PENTHOUSE_3: &[Op] = &[
    (LIGHT, [5, 0, 10, 5, 2, 10]),
    (LIGHT, [8, 0, 10, 8, 2, 10]),
    (BLACK, [6, -1, 7, 7, -1, 8]),
];

pub(super) fn entry(p: &mut Painter<'_, '_>, cell: Node<'_>) {
    p.boxes(ENTRY_ROOM_1);
    p.doors(
        cell,
        &[
            (NORTH, [3, 1, 7], [4, 2, 7]),
            (WEST, [0, 1, 3], [1, 2, 4]),
            (EAST, [6, 1, 3], [7, 2, 4]),
        ],
    );
}

/// The walls of the core room, one layer at a time.
fn core_walls(p: &mut Painter<'_, '_>) {
    p.fill(LIGHT, [0, 7, 0], [0, 7, 15]);
    p.fill(LIGHT, [15, 7, 0], [15, 7, 15]);
    p.fill(LIGHT, [1, 7, 0], [15, 7, 0]);
    p.fill(LIGHT, [1, 7, 15], [14, 7, 15]);
    for y in 1..=6 {
        let block = if y == 2 || y == 6 { GRAY } else { LIGHT };
        for x in [0, 15] {
            p.fill(block, [x, y, 0], [x, y, 1]);
            p.fill(block, [x, y, 6], [x, y, 9]);
            p.fill(block, [x, y, 14], [x, y, 15]);
        }
        p.fill(block, [1, y, 0], [1, y, 0]);
        p.fill(block, [6, y, 0], [9, y, 0]);
        p.fill(block, [14, y, 0], [14, y, 0]);
        p.fill(block, [1, y, 15], [14, y, 15]);
    }
}

pub(super) fn core(p: &mut Painter<'_, '_>) {
    p.on_water(GRAY, [1, 8, 0], [14, 8, 14]);
    core_walls(p);
    p.fill(BLACK, [6, 3, 6], [9, 6, 9]);
    p.fill(GOLD, [7, 4, 7], [8, 5, 8]);
    for y in [3, 6] {
        for x in [6, 9] {
            p.put(LAMP, [x, y, 6]);
            p.put(LAMP, [x, y, 9]);
        }
    }
    p.boxes(CORE_ROOM_1);
}

// ponytail: the elder guardians of the penthouse and the wings are not spawned, as worldgen
// writes no entities yet. Upgrade path: entities in the feature region and in storage.
pub(super) fn penthouse(p: &mut Painter<'_, '_>) {
    p.boxes(PENTHOUSE_1);
    for i in [2, 5, 8, 11] {
        p.put(LAMP, [0, 0, i]);
        p.put(LAMP, [13, 0, i]);
        p.put(LAMP, [i, 0, 0]);
    }
    p.boxes(PENTHOUSE_2);
    for x in [3, 10] {
        for z in [2, 5, 8] {
            p.fill(LIGHT, [x, 0, z], [x, 2, z]);
        }
    }
    p.boxes(PENTHOUSE_3);
    p.water([6, -1, 3], [7, -1, 4]);
}
