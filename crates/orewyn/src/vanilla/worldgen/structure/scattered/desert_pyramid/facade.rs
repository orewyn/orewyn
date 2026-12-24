//! The terracotta: the floor pattern and the figures on the towers and the front.

use super::super::super::coded::Painter;

const CUT: &str = "cut_sandstone";
const CHISELED: &str = "chiseled_sandstone";
const ORANGE: &str = "orange_terracotta";

/// A row of the figure on a tower: the outer blocks and the middle one, from Y 2 up.
const FIGURE: [(&str, &str); 7] = [
    (CUT, ORANGE),
    (CUT, ORANGE),
    (ORANGE, CHISELED),
    (CUT, ORANGE),
    (ORANGE, CHISELED),
    (ORANGE, ORANGE),
    (CUT, CUT),
];

pub(super) fn floor(p: &mut Painter<'_, '_>) {
    p.sets(
        ORANGE,
        &[
            [10, 0, 7],
            [10, 0, 8],
            [9, 0, 9],
            [11, 0, 9],
            [8, 0, 10],
            [12, 0, 10],
            [7, 0, 10],
            [13, 0, 10],
            [9, 0, 11],
            [11, 0, 11],
            [10, 0, 12],
            [10, 0, 13],
        ],
    );
    p.set([10, 0, 10], "blue_terracotta");
}

pub(super) fn figures(p: &mut Painter<'_, '_>) {
    // The outer sides of the towers, then their fronts.
    for x in [0, 20] {
        for (y, (outer, middle)) in (2..).zip(FIGURE) {
            p.set([x, y, 1], outer);
            p.set([x, y, 2], middle);
            p.set([x, y, 3], outer);
        }
    }
    for x in [2, 18] {
        for (y, (outer, middle)) in (2..).zip(FIGURE) {
            p.set([x - 1, y, 0], outer);
            p.set([x, y, 0], middle);
            p.set([x + 1, y, 0], outer);
        }
    }
    p.fill([8, 4, 0], [12, 6, 0], CUT);
    p.sets("air", &[[8, 6, 0], [12, 6, 0]]);
    p.set([9, 5, 0], ORANGE);
    p.set([10, 5, 0], CHISELED);
    p.set([11, 5, 0], ORANGE);
}
