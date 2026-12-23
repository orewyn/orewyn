//! The corridors of the castle.

use super::draw::Draw;

/// The loot of the chests in the turning corridors.
const LOOT: &str = "minecraft:chests/nether_bridge";

/// The floor, the room and the roof that the small corridors share; `walls` comes between.
fn small(d: &mut Draw<'_, '_>, walls: impl FnOnce(&mut Draw<'_, '_>)) {
    d.bricks(&[[0, 0, 0, 4, 1, 4]]);
    d.air(&[[0, 2, 0, 4, 5, 4]]);
    walls(d);
    d.bricks(&[[0, 6, 0, 4, 6, 4]]);
    d.pillars([0, 0, 4, 4]);
}

/// `CastleSmallCorridorPiece.postProcess`.
pub(super) fn corridor(d: &mut Draw<'_, '_>) {
    small(d, |d| {
        d.bricks(&[[0, 2, 0, 0, 5, 4], [4, 2, 0, 4, 5, 4]]);
        let ns = d.p.ns;
        for (x, z) in [(0, 1), (0, 3), (4, 1), (4, 3)] {
            d.boxed([x, 3, z, x, 4, z], ns);
        }
    });
}

/// `CastleSmallCorridorCrossingPiece.postProcess`.
pub(super) fn crossing(d: &mut Draw<'_, '_>) {
    small(d, |d| {
        d.bricks(&[
            [0, 2, 0, 0, 5, 0],
            [4, 2, 0, 4, 5, 0],
            [0, 2, 4, 0, 5, 4],
            [4, 2, 4, 4, 5, 4],
        ]);
    });
}

/// The fence windows of the back wall of a turning corridor.
fn back_windows(d: &mut Draw<'_, '_>) {
    let we = d.p.we;
    d.boxed([1, 3, 4, 1, 4, 4], we);
    d.boxed([3, 3, 4, 3, 4, 4], we);
}

fn chest(d: &mut Draw<'_, '_>, chest: bool, x: i32) {
    if chest {
        d.frame.create_chest(d.ctx, d.site, [x, 2, 3], LOOT);
    }
}

/// `CastleSmallCorridorLeftTurnPiece.postProcess`.
pub(super) fn left_turn(d: &mut Draw<'_, '_>, with_chest: bool) {
    small(d, |d| {
        d.bricks(&[[4, 2, 0, 4, 5, 4]]);
        let ns = d.p.ns;
        d.boxed([4, 3, 1, 4, 4, 1], ns);
        d.boxed([4, 3, 3, 4, 4, 3], ns);
        d.bricks(&[[0, 2, 0, 0, 5, 0], [0, 2, 4, 3, 5, 4]]);
        back_windows(d);
        chest(d, with_chest, 3);
    });
}

/// `CastleSmallCorridorRightTurnPiece.postProcess`.
pub(super) fn right_turn(d: &mut Draw<'_, '_>, with_chest: bool) {
    small(d, |d| {
        d.bricks(&[[0, 2, 0, 0, 5, 4]]);
        let ns = d.p.ns;
        d.boxed([0, 3, 1, 0, 4, 1], ns);
        d.boxed([0, 3, 3, 0, 4, 3], ns);
        d.bricks(&[[4, 2, 0, 4, 5, 0], [1, 2, 4, 4, 5, 4]]);
        back_windows(d);
        chest(d, with_chest, 1);
    });
}

/// `CastleCorridorStairsPiece.postProcess`.
pub(super) fn stairs(d: &mut Draw<'_, '_>) {
    let steps = d
        .ctx
        .region
        .shared
        .registry
        .with(d.p.stairs, "facing", "south");
    let ns = d.p.ns;
    for step in 0..=9 {
        let floor = (7 - step).max(1);
        let roof = (floor + 5).max(14 - step).min(13);
        d.bricks(&[[0, 0, step, 4, floor, step]]);
        d.air(&[[1, floor + 1, step, 3, roof - 1, step]]);
        if step <= 6 {
            for x in 1..=3 {
                d.set([x, floor + 1, step], steps);
            }
        }
        d.bricks(&[
            [0, roof, step, 4, roof, step],
            [0, floor + 1, step, 0, roof - 1, step],
            [4, floor + 1, step, 4, roof - 1, step],
        ]);
        if step & 1 == 0 {
            d.boxed([0, floor + 2, step, 0, floor + 3, step], ns);
            d.boxed([4, floor + 2, step, 4, floor + 3, step], ns);
        }
        d.pillars([0, step, 4, step]);
    }
}

/// `CastleCorridorTBalconyPiece.postProcess`.
pub(super) fn balcony(d: &mut Draw<'_, '_>) {
    let (we, ns) = (d.p.we, d.p.ns);
    d.bricks(&[[0, 0, 0, 8, 1, 8]]);
    d.air(&[[0, 2, 0, 8, 5, 8]]);
    d.bricks(&[[0, 6, 0, 8, 6, 5], [0, 2, 0, 2, 5, 0], [6, 2, 0, 8, 5, 0]]);
    d.boxed([1, 3, 0, 1, 4, 0], we);
    d.boxed([7, 3, 0, 7, 4, 0], we);
    d.bricks(&[[0, 2, 4, 8, 2, 8]]);
    d.air(&[[1, 1, 4, 2, 2, 4], [6, 1, 4, 7, 2, 4]]);
    d.boxed([1, 3, 8, 7, 3, 8], we);
    d.set([0, 3, 8], d.p.joined(d.ctx, ["east", "south"]));
    d.set([8, 3, 8], d.p.joined(d.ctx, ["west", "south"]));
    d.boxed([0, 3, 6, 0, 3, 7], ns);
    d.boxed([8, 3, 6, 8, 3, 7], ns);
    d.bricks(&[
        [0, 3, 4, 0, 5, 5],
        [8, 3, 4, 8, 5, 5],
        [1, 3, 5, 2, 5, 5],
        [6, 3, 5, 7, 5, 5],
    ]);
    d.boxed([1, 4, 5, 1, 5, 5], we);
    d.boxed([7, 4, 5, 7, 5, 5], we);
    d.pillars([0, 0, 8, 5]);
}
