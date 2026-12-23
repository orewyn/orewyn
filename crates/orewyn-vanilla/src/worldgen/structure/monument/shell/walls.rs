//! The lower, middle and upper walls around the sides and the back.

use super::super::painter::{GRAY, LIGHT, Op, Painter};

const LOWER_WALL_1: &[Op] = &[
    (LIGHT, [52, 5, 52, 52, 5, 52]),
    (GRAY, [51, 1, 52, 53, 3, 52]),
    (GRAY, [52, 1, 51, 52, 3, 53]),
];

fn lower_left(p: &mut Painter<'_, '_>) {
    p.fill(GRAY, [0, 0, 21], [6, 0, 57]);
    p.water([0, 1, 21], [6, 7, 57]);
    p.fill(GRAY, [4, 4, 21], [6, 4, 53]);
    for i in 0..4 {
        p.fill(LIGHT, [i, i + 1, 21], [i, i + 1, 57 - i]);
    }
    for z in (23..53).step_by(3) {
        p.put(LIGHT, [5, 5, z]);
    }
    p.put(LIGHT, [5, 5, 52]);
    // Vanilla places the steps twice.
    for i in 0..4 {
        p.fill(LIGHT, [i, i + 1, 21], [i, i + 1, 57 - i]);
    }
    p.fill(GRAY, [4, 1, 52], [6, 3, 52]);
    p.fill(GRAY, [5, 1, 51], [5, 3, 53]);
}

fn lower_right(p: &mut Painter<'_, '_>) {
    p.fill(GRAY, [51, 0, 21], [57, 0, 57]);
    p.water([51, 1, 21], [57, 7, 57]);
    p.fill(GRAY, [51, 4, 21], [53, 4, 53]);
    for i in 0..4 {
        p.fill(LIGHT, [57 - i, i + 1, 21], [57 - i, i + 1, 57 - i]);
    }
    for z in (23..53).step_by(3) {
        p.put(LIGHT, [52, 5, z]);
    }
    p.boxes(LOWER_WALL_1);
}

pub(super) fn lower(p: &mut Painter<'_, '_>) {
    if p.meets((0, 21), (6, 58)) {
        lower_left(p);
    }
    if p.meets((51, 21), (58, 58)) {
        lower_right(p);
    }
    if p.meets((0, 51), (57, 57)) {
        p.fill(GRAY, [7, 0, 51], [50, 0, 57]);
        p.water([7, 1, 51], [50, 10, 57]);
        for i in 0..4 {
            p.fill(LIGHT, [i + 1, i + 1, 57 - i], [56 - i, i + 1, 57 - i]);
        }
    }
}

fn middle_back(p: &mut Painter<'_, '_>) {
    p.fill(GRAY, [14, 0, 44], [43, 0, 50]);
    p.water([14, 1, 44], [43, 10, 50]);
    for x in (12..=45).step_by(3) {
        p.put(LIGHT, [x, 9, 45]);
        p.put(LIGHT, [x, 9, 52]);
        if [12, 18, 24, 33, 39, 45].contains(&x) {
            for (y, z) in [
                (9, 47),
                (9, 50),
                (10, 45),
                (10, 46),
                (10, 51),
                (10, 52),
                (11, 47),
                (11, 50),
                (12, 48),
                (12, 49),
            ] {
                p.put(LIGHT, [x, y, z]);
            }
        }
    }
    for i in 0..3 {
        p.fill(GRAY, [8 + i, 5 + i, 54], [49 - i, 5 + i, 54]);
    }
    p.fill(LIGHT, [11, 8, 54], [46, 8, 54]);
    p.fill(GRAY, [14, 8, 44], [43, 8, 53]);
}

pub(super) fn middle(p: &mut Painter<'_, '_>) {
    if p.meets((7, 21), (13, 50)) {
        p.fill(GRAY, [7, 0, 21], [13, 0, 50]);
        p.water([7, 1, 21], [13, 10, 50]);
        p.fill(GRAY, [11, 8, 21], [13, 8, 53]);
        for i in 0..4 {
            p.fill(LIGHT, [i + 7, i + 5, 21], [i + 7, i + 5, 54]);
        }
        for z in (21..=45).step_by(3) {
            p.put(LIGHT, [12, 9, z]);
        }
    }
    if p.meets((44, 21), (50, 54)) {
        p.fill(GRAY, [44, 0, 21], [50, 0, 50]);
        p.water([44, 1, 21], [50, 10, 50]);
        p.fill(GRAY, [44, 8, 21], [46, 8, 53]);
        for i in 0..4 {
            p.fill(LIGHT, [50 - i, i + 5, 21], [50 - i, i + 5, 54]);
        }
        for z in (21..=45).step_by(3) {
            p.put(LIGHT, [45, 9, z]);
        }
    }
    if p.meets((8, 44), (49, 54)) {
        middle_back(p);
    }
}

/// One side of the upper wall; `outer` is its column at the edge and `towards` points in.
fn upper_side(p: &mut Painter<'_, '_>, [x0, x1]: [i32; 2], [outer, towards]: [i32; 2]) {
    p.fill(GRAY, [x0, 0, 21], [x1, 0, 43]);
    p.water([x0, 1, 22], [x1, 14, 43]);
    let inner = outer + 4 * towards;
    let (a, b) = (
        inner.min(inner + 2 * towards),
        inner.max(inner + 2 * towards),
    );
    p.fill(GRAY, [a, 12, 22], [b, 12, 39]);
    p.fill(LIGHT, [a, 12, 21], [b, 12, 21]);
    for i in 0..4 {
        let x = outer + i * towards;
        p.fill(LIGHT, [x, i + 9, 21], [x, i + 9, 43 - i]);
    }
    for z in (23..=39).step_by(3) {
        p.put(LIGHT, [outer + 5 * towards, 13, z]);
    }
}

pub(super) fn upper(p: &mut Painter<'_, '_>) {
    if p.meets((14, 21), (20, 43)) {
        upper_side(p, [14, 20], [14, 1]);
    }
    if p.meets((37, 21), (43, 43)) {
        upper_side(p, [37, 43], [43, -1]);
    }
    if p.meets((15, 37), (42, 43)) {
        p.fill(GRAY, [21, 0, 37], [36, 0, 43]);
        p.water([21, 1, 37], [36, 14, 43]);
        p.fill(GRAY, [21, 12, 37], [36, 12, 39]);
        for i in 0..4 {
            p.fill(LIGHT, [15 + i, i + 9, 43 - i], [42 - i, i + 9, 43 - i]);
        }
        for x in (21..=36).step_by(3) {
            p.put(LIGHT, [x, 13, 38]);
        }
    }
}
