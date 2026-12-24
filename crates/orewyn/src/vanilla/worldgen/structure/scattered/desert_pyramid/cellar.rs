//! The sand cellar beside the pyramid, where the suspicious sand lies.

use super::super::super::coded::Painter;
use super::super::super::geom::Pos;
use crate::vanilla::worldgen::random::RandomSource;

const CUT: &str = "cut_sandstone";
const CHISELED: &str = "chiseled_sandstone";
const ORANGE: &str = "orange_terracotta";

/// Where `postProcess` notes a block that may turn suspicious (`placeSand`).
pub(super) fn sand() -> impl Iterator<Item = Pos> {
    let room =
        (-3..=-1).flat_map(|y| (14..=18).flat_map(move |x| (11..=15).map(move |z| [x, y, z])));
    let niches = [[19, 13], [13, 13], [16, 16], [16, 10]]
        .into_iter()
        .flat_map(|[x, z]| [[x, -3, z], [x, -2, z]]);
    room.chain(niches)
}

/// The corners of the collapsed roof, on the Y of the pyramid's floor.
pub(super) const ROOF: (Pos, Pos) = ([14, 0, 11], [18, 0, 15]);

pub(super) fn stairs(p: &mut Painter<'_, '_>) {
    for (x, y) in [(13, -1), (14, -2), (15, -3)] {
        p.set([x, y, 17], "sandstone_stairs[facing=west]");
    }
    let variant = p
        .ctx
        .region
        .level_random()
        .is_some_and(RandomSource::next_boolean);
    let (first, second) = if variant {
        ("sand", "sandstone")
    } else {
        ("sandstone", "sand")
    };
    p.sets(
        "sand",
        &[
            [12, 0, 17],
            [13, 0, 17],
            [14, 0, 17],
            [15, 0, 17],
            [16, 0, 17],
            [14, -1, 17],
        ],
    );
    p.set([15, -1, 17], first);
    p.set([16, -1, 17], second);
    p.set([15, -2, 17], "sand");
    p.set([16, -2, 17], "sandstone");
    p.set([16, -3, 17], "sand");
}

pub(super) fn room(p: &mut Painter<'_, '_>) {
    for (y, block) in [(-3, CUT), (-2, CHISELED), (-1, CUT)] {
        p.refill([13, y, 10], [13, y, 15], block);
        p.refill([19, y, 10], [19, y, 15], block);
        p.refill([13, y, 10], [19, y, 11], block);
        p.refill([13, y, 16], [19, y, 16], block);
    }
    roof(p);
    pattern(p);
}

/// `placeCollapsedRoof`: mostly sand, drawn from the level's random source.
fn roof(p: &mut Painter<'_, '_>) {
    let ([x0, y, z0], [x1, _, z1]) = ROOF;
    for x in x0..=x1 {
        for z in z0..=z1 {
            let random = p.ctx.region.level_random();
            let stone = random.is_some_and(|r| r.next_float() < 0.33);
            p.set([x, y, z], if stone { "sandstone" } else { "sand" });
        }
    }
}

/// The floor of the room and the four niches.
fn pattern(p: &mut Painter<'_, '_>) {
    p.set([16, -4, 13], "blue_terracotta");
    p.sets(
        ORANGE,
        &[
            [17, -4, 12],
            [17, -4, 14],
            [15, -4, 12],
            [15, -4, 14],
            [18, -4, 13],
            [14, -4, 13],
            [16, -4, 15],
            [16, -4, 11],
        ],
    );
    p.set([19, -4, 13], ORANGE);
    p.set([20, -3, 13], CUT);
    p.set([20, -2, 13], CHISELED);
    p.set([13, -4, 13], ORANGE);
    p.set([12, -3, 13], CUT);
    p.set([12, -2, 13], CHISELED);
    p.sets(ORANGE, &[[16, -4, 16], [16, -4, 10]]);
    p.set([16, -3, 9], CUT);
    p.set([16, -2, 9], CHISELED);
}
