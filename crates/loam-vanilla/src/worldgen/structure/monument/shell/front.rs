//! The two wings, the entrance and the roof.

use super::super::painter::{BLACK, GRAY, LAMP, LIGHT, Op, Painter};

const ENTRANCE_WALL_1: &[Op] = &[
    (GRAY, [21, 12, 21, 36, 12, 21]),
    (GRAY, [17, 11, 21, 40, 11, 21]),
    (GRAY, [16, 10, 21, 41, 10, 21]),
    (GRAY, [15, 7, 21, 42, 9, 21]),
    (GRAY, [16, 6, 21, 41, 6, 21]),
    (GRAY, [17, 5, 21, 40, 5, 21]),
    (GRAY, [21, 4, 21, 36, 4, 21]),
    (GRAY, [22, 3, 21, 26, 3, 21]),
    (GRAY, [31, 3, 21, 35, 3, 21]),
    (GRAY, [23, 2, 21, 25, 2, 21]),
    (GRAY, [32, 2, 21, 34, 2, 21]),
    (LIGHT, [28, 4, 20, 29, 4, 21]),
    (LIGHT, [27, 3, 21, 27, 3, 21]),
    (LIGHT, [30, 3, 21, 30, 3, 21]),
    (LIGHT, [26, 2, 21, 26, 2, 21]),
    (LIGHT, [31, 2, 21, 31, 2, 21]),
    (LIGHT, [25, 1, 21, 25, 1, 21]),
    (LIGHT, [32, 1, 21, 32, 1, 21]),
];

const ROOF_PIECE_1: &[Op] = &[
    (GRAY, [25, 16, 25, 32, 16, 32]),
    (LIGHT, [25, 17, 25, 25, 19, 25]),
    (LIGHT, [32, 17, 25, 32, 19, 25]),
    (LIGHT, [25, 17, 32, 25, 19, 32]),
    (LIGHT, [32, 17, 32, 32, 19, 32]),
    (LIGHT, [26, 20, 26, 26, 20, 26]),
    (LIGHT, [27, 21, 27, 27, 21, 27]),
    (LAMP, [27, 20, 27, 27, 20, 27]),
    (LIGHT, [26, 20, 31, 26, 20, 31]),
    (LIGHT, [27, 21, 30, 27, 21, 30]),
    (LAMP, [27, 20, 30, 27, 20, 30]),
    (LIGHT, [31, 20, 31, 31, 20, 31]),
    (LIGHT, [30, 21, 30, 30, 21, 30]),
    (LAMP, [30, 20, 30, 30, 20, 30]),
    (LIGHT, [31, 20, 26, 31, 20, 26]),
    (LIGHT, [30, 21, 27, 30, 21, 27]),
    (LAMP, [30, 20, 27, 30, 20, 27]),
    (GRAY, [28, 21, 27, 29, 21, 27]),
    (GRAY, [27, 21, 28, 27, 21, 29]),
    (GRAY, [28, 21, 30, 29, 21, 30]),
    (GRAY, [30, 21, 28, 30, 21, 29]),
];

/// The steps of a wing's roof.
fn wing_roof(p: &mut Painter<'_, '_>, x: i32) {
    for i in 0..4 {
        p.fill(LIGHT, [x + i, i + 1, i], [x + i, i + 1, 20]);
        p.fill(LIGHT, [x + i + 7, i + 5, i + 7], [x + i + 7, i + 5, 20]);
        p.fill(LIGHT, [x + 17 - i, i + 5, i + 7], [x + 17 - i, i + 5, 20]);
        p.fill(LIGHT, [x + 24 - i, i + 1, i], [x + 24 - i, i + 1, 20]);
        p.fill(LIGHT, [x + i + 1, i + 1, i], [x + 23 - i, i + 1, i]);
        p.fill(LIGHT, [x + i + 8, i + 5, i + 7], [x + 16 - i, i + 5, i + 7]);
    }
}

pub(super) fn wing(p: &mut Painter<'_, '_>, flipped: bool, x: i32) {
    if !p.meets((x, 0), (x + 23, 20)) {
        return;
    }
    p.fill(GRAY, [x, 0, 0], [x + 24, 0, 20]);
    p.water([x, 1, 0], [x + 24, 10, 20]);
    wing_roof(p, x);
    p.fill(GRAY, [x + 4, 4, 4], [x + 6, 4, 20]);
    p.fill(GRAY, [x + 7, 4, 4], [x + 17, 4, 6]);
    p.fill(GRAY, [x + 18, 4, 4], [x + 20, 4, 20]);
    p.fill(GRAY, [x + 11, 8, 11], [x + 13, 8, 20]);
    for z in [12, 15, 18] {
        p.put(LIGHT, [x + 12, 9, z]);
    }
    let (left, right) = if flipped {
        (x + 19, x + 5)
    } else {
        (x + 5, x + 19)
    };
    for z in (5..=20).rev().step_by(3) {
        p.put(LIGHT, [left, 5, z]);
    }
    for z in (7..=19).rev().step_by(3) {
        p.put(LIGHT, [right, 5, z]);
    }
    for i in 0..4 {
        let column = if flipped {
            x + 24 - (17 - i * 3)
        } else {
            x + 17 - i * 3
        };
        p.put(LIGHT, [column, 5, 5]);
    }
    p.put(LIGHT, [right, 5, 5]);
    p.fill(GRAY, [x + 11, 1, 12], [x + 13, 7, 12]);
    p.fill(GRAY, [x + 12, 1, 11], [x + 12, 7, 13]);
}

pub(super) fn entrance_archs(p: &mut Painter<'_, '_>) {
    if !p.meets((22, 5), (35, 17)) {
        return;
    }
    p.water([25, 0, 0], [32, 8, 20]);
    for i in 0..4 {
        let z = 5 + i * 4;
        p.fill(LIGHT, [24, 2, z], [24, 4, z]);
        p.fill(LIGHT, [22, 4, z], [23, 4, z]);
        p.put(LIGHT, [25, 5, z]);
        p.put(LIGHT, [26, 6, z]);
        p.put(LAMP, [26, 5, z]);
        p.fill(LIGHT, [33, 2, z], [33, 4, z]);
        p.fill(LIGHT, [34, 4, z], [35, 4, z]);
        p.put(LIGHT, [32, 5, z]);
        p.put(LIGHT, [31, 6, z]);
        p.put(LAMP, [31, 5, z]);
        p.fill(GRAY, [27, 6, z], [30, 6, z]);
    }
}

/// The dark prismarine pattern above the entrance.
fn entrance_pattern(p: &mut Painter<'_, '_>) {
    for i in 0..7 {
        p.put(BLACK, [28 - i, 6 + i, 21]);
        p.put(BLACK, [29 + i, 6 + i, 21]);
    }
    for i in 0..4 {
        p.put(BLACK, [28 - i, 9 + i, 21]);
        p.put(BLACK, [29 + i, 9 + i, 21]);
    }
    p.put(BLACK, [28, 12, 21]);
    p.put(BLACK, [29, 12, 21]);
    for i in 0..3 {
        p.put(BLACK, [22 - i * 2, 8, 21]);
        p.put(BLACK, [22 - i * 2, 9, 21]);
        p.put(BLACK, [35 + i * 2, 8, 21]);
        p.put(BLACK, [35 + i * 2, 9, 21]);
    }
}

pub(super) fn entrance_wall(p: &mut Painter<'_, '_>) {
    if !p.meets((15, 20), (42, 21)) {
        return;
    }
    p.fill(GRAY, [15, 0, 21], [42, 0, 21]);
    p.water([26, 1, 21], [31, 3, 21]);
    p.boxes(ENTRANCE_WALL_1);
    entrance_pattern(p);
    p.water([15, 13, 21], [42, 15, 21]);
    // The water that rounds off the two ends of the wall: x from, x to, height.
    for (from, to, top) in [
        (15, 15, 6),
        (16, 16, 5),
        (17, 20, 4),
        (21, 21, 3),
        (22, 22, 2),
        (23, 24, 1),
        (42, 42, 6),
        (41, 41, 5),
        (37, 40, 4),
        (36, 36, 3),
        (33, 34, 1),
        (35, 35, 2),
    ] {
        p.water([from, 1, 21], [to, top, 21]);
    }
}

pub(super) fn roof(p: &mut Painter<'_, '_>) {
    if !p.meets((21, 21), (36, 36)) {
        return;
    }
    p.fill(GRAY, [21, 0, 22], [36, 0, 36]);
    p.water([21, 1, 22], [36, 23, 36]);
    for i in 0..4 {
        p.fill(LIGHT, [21 + i, 13 + i, 21 + i], [36 - i, 13 + i, 21 + i]);
        p.fill(LIGHT, [21 + i, 13 + i, 36 - i], [36 - i, 13 + i, 36 - i]);
        p.fill(LIGHT, [21 + i, 13 + i, 22 + i], [21 + i, 13 + i, 35 - i]);
        p.fill(LIGHT, [36 - i, 13 + i, 22 + i], [36 - i, 13 + i, 35 - i]);
    }
    p.boxes(ROOF_PIECE_1);
}
