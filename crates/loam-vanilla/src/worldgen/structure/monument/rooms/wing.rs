//! The two wing rooms.

use super::super::painter::{BLACK, LAMP, LIGHT, Op, Painter};

const WING_ROOM_1: &[Op] = &[
    (LIGHT, [7, 0, 6, 15, 0, 16]),
    (LIGHT, [6, 0, 6, 6, 3, 20]),
    (LIGHT, [16, 0, 6, 16, 3, 20]),
    (LIGHT, [7, 1, 7, 7, 1, 20]),
    (LIGHT, [15, 1, 7, 15, 1, 20]),
    (LIGHT, [7, 1, 6, 9, 3, 6]),
    (LIGHT, [13, 1, 6, 15, 3, 6]),
    (LIGHT, [8, 1, 7, 9, 1, 7]),
    (LIGHT, [13, 1, 7, 14, 1, 7]),
    (LIGHT, [9, 0, 5, 13, 0, 5]),
    (BLACK, [10, 0, 7, 12, 0, 7]),
    (BLACK, [8, 0, 10, 8, 0, 12]),
    (BLACK, [14, 0, 10, 14, 0, 12]),
];

const WING_ROOM_2: &[Op] = &[
    (LAMP, [10, 0, 10, 10, 0, 10]),
    (LAMP, [12, 0, 10, 12, 0, 10]),
    (LAMP, [10, 0, 12, 10, 0, 12]),
    (LAMP, [12, 0, 12, 12, 0, 12]),
    (LAMP, [8, 3, 6, 8, 3, 6]),
    (LAMP, [14, 3, 6, 14, 3, 6]),
    (LIGHT, [4, 2, 4, 4, 2, 4]),
    (LAMP, [4, 1, 4, 4, 1, 4]),
    (LIGHT, [4, 0, 4, 4, 0, 4]),
    (LIGHT, [18, 2, 4, 18, 2, 4]),
    (LAMP, [18, 1, 4, 18, 1, 4]),
    (LIGHT, [18, 0, 4, 18, 0, 4]),
    (LIGHT, [4, 2, 18, 4, 2, 18]),
    (LAMP, [4, 1, 18, 4, 1, 18]),
    (LIGHT, [4, 0, 18, 4, 0, 18]),
    (LIGHT, [18, 2, 18, 18, 2, 18]),
    (LAMP, [18, 1, 18, 18, 1, 18]),
    (LIGHT, [18, 0, 18, 18, 0, 18]),
    (LIGHT, [9, 7, 20, 9, 7, 20]),
    (LIGHT, [13, 7, 20, 13, 7, 20]),
    (LIGHT, [6, 0, 21, 7, 4, 21]),
    (LIGHT, [15, 0, 21, 16, 4, 21]),
];

const WING_ROOM_3: &[Op] = &[
    (LIGHT, [9, 3, 18, 13, 3, 20]),
    (LIGHT, [9, 0, 18, 9, 2, 18]),
    (LIGHT, [13, 0, 18, 13, 2, 18]),
];

/// The first design, with a sunken floor.
fn sunken(p: &mut Painter<'_, '_>) {
    for i in 0..4 {
        p.fill(LIGHT, [10 - i, 3 - i, 20 - i], [12 + i, 3 - i, 20]);
    }
    p.boxes(WING_ROOM_1);
    for z in [18, 15, 12, 9] {
        p.put(LAMP, [6, 3, z]);
        p.put(LAMP, [16, 3, z]);
    }
    p.boxes(WING_ROOM_2);
}

/// The second design, with pillars.
fn pillared(p: &mut Painter<'_, '_>) {
    p.boxes(WING_ROOM_3);
    for x in [9, 13] {
        p.put(LIGHT, [x, 6, 20]);
        p.put(LAMP, [x, 5, 20]);
        p.put(LIGHT, [x, 4, 20]);
    }
    p.fill(LIGHT, [7, 3, 7], [15, 3, 14]);
    for x in [10, 12] {
        p.fill(LIGHT, [x, 0, 10], [x, 6, 10]);
        p.fill(LIGHT, [x, 0, 12], [x, 6, 12]);
        for (y, z) in [(0, 10), (0, 12), (4, 10), (4, 12)] {
            p.put(LAMP, [x, y, z]);
        }
    }
    for x in [8, 14] {
        p.fill(LIGHT, [x, 0, 7], [x, 2, 7]);
        p.fill(LIGHT, [x, 0, 14], [x, 2, 14]);
    }
    p.fill(BLACK, [8, 3, 8], [8, 3, 13]);
    p.fill(BLACK, [14, 3, 8], [14, 3, 13]);
}

pub(super) fn wing(p: &mut Painter<'_, '_>, design: i32) {
    if design == 0 {
        sunken(p);
    } else {
        pillared(p);
    }
}
