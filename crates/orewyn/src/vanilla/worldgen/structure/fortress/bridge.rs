//! The bridges: straight, crossing and the broken end.

use super::draw::Draw;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// `BridgeCrossing.postProcess`.
pub(super) fn crossing(d: &mut Draw<'_, '_>) {
    d.bricks(&[[7, 3, 0, 11, 4, 18], [0, 3, 7, 18, 4, 11]]);
    d.air(&[[8, 5, 0, 10, 7, 18], [0, 5, 8, 18, 7, 10]]);
    d.bricks(&[
        [7, 5, 0, 7, 5, 7],
        [7, 5, 11, 7, 5, 18],
        [11, 5, 0, 11, 5, 7],
        [11, 5, 11, 11, 5, 18],
        [0, 5, 7, 7, 5, 7],
        [11, 5, 7, 18, 5, 7],
        [0, 5, 11, 7, 5, 11],
        [11, 5, 11, 18, 5, 11],
        [7, 2, 0, 11, 2, 5],
        [7, 2, 13, 11, 2, 18],
        [7, 0, 0, 11, 1, 3],
        [7, 0, 15, 11, 1, 18],
    ]);
    d.pillars([7, 0, 11, 2]);
    d.pillars([7, 16, 11, 18]);
    d.bricks(&[
        [0, 2, 7, 5, 2, 11],
        [13, 2, 7, 18, 2, 11],
        [0, 0, 7, 3, 1, 11],
        [15, 0, 7, 18, 1, 11],
    ]);
    d.pillars([0, 7, 2, 11]);
    d.pillars([16, 7, 18, 11]);
}

/// `BridgeStraight.postProcess`.
pub(super) fn straight(d: &mut Draw<'_, '_>) {
    d.bricks(&[[0, 3, 0, 4, 4, 18]]);
    d.air(&[[1, 5, 0, 3, 7, 18]]);
    d.bricks(&[
        [0, 5, 0, 0, 5, 18],
        [4, 5, 0, 4, 5, 18],
        [0, 2, 0, 4, 2, 5],
        [0, 2, 13, 4, 2, 18],
        [0, 0, 0, 4, 1, 3],
        [0, 0, 15, 4, 1, 18],
    ]);
    d.pillars([0, 0, 4, 2]);
    d.pillars([0, 16, 4, 18]);
    let (nse, nsw) = (d.p.nse, d.p.nsw);
    for (x, state) in [(0, nse), (4, nsw)] {
        for (y, z) in [(1, 1), (3, 4), (3, 14), (1, 17)] {
            d.boxed([x, y, z, x, 4, z], state);
        }
    }
}

/// `BridgeEndFiller.postProcess`, which draws from the piece's own seed.
pub(super) fn end_filler(d: &mut Draw<'_, '_>, seed: i32) {
    let mut random = LegacyRandom::new(i64::from(seed));
    let mut beam = |d: &mut Draw<'_, '_>, [x, y]: [i32; 2], bound: i32| {
        let z = random.next_int_bounded(bound);
        d.bricks(&[[x, y, 0, x, y, z]]);
    };
    for x in 0..=4 {
        for y in 3..=4 {
            beam(d, [x, y], 8);
        }
    }
    beam(d, [0, 5], 8);
    beam(d, [4, 5], 8);
    for x in 0..=4 {
        beam(d, [x, 2], 5);
    }
    for x in 0..=4 {
        for y in 0..=1 {
            beam(d, [x, y], 3);
        }
    }
}
