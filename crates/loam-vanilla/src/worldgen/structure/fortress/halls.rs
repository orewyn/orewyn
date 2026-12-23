//! The two large halls of the castle: the entrance and the nether wart room.

use super::draw::Draw;

/// The walls, the ceiling and the crenellated roof that both halls share. `gate` is the
/// lintel over the entrance's doorway, which comes before the fences.
fn shell(d: &mut Draw<'_, '_>, gate: bool) {
    d.bricks(&[[0, 3, 0, 12, 4, 12]]);
    d.air(&[[0, 5, 0, 12, 13, 12]]);
    d.bricks(&[
        [0, 5, 0, 1, 12, 12],
        [11, 5, 0, 12, 12, 12],
        [2, 5, 11, 4, 12, 12],
        [8, 5, 11, 10, 12, 12],
        [5, 9, 11, 7, 12, 12],
        [2, 5, 0, 4, 12, 1],
        [8, 5, 0, 10, 12, 1],
        [5, 9, 0, 7, 12, 1],
        [2, 11, 2, 10, 12, 10],
    ]);
    if gate {
        d.boxed([5, 8, 0, 7, 8, 0], d.p.fence);
    }
    let (we, ns) = (d.p.we, d.p.ns);
    for i in (1..=11).step_by(2) {
        d.boxed([i, 10, 0, i, 11, 0], we);
        d.boxed([i, 10, 12, i, 11, 12], we);
        d.boxed([0, 10, i, 0, 11, i], ns);
        d.boxed([12, 10, i, 12, 11, i], ns);
        for at in [[i, 13, 0], [i, 13, 12], [0, 13, i], [12, 13, i]] {
            d.set(at, d.p.bricks);
        }
        if i != 11 {
            d.set([i + 1, 13, 0], we);
            d.set([i + 1, 13, 12], we);
            d.set([0, 13, i + 1], ns);
            d.set([12, 13, i + 1], ns);
        }
    }
    for (at, sides) in [
        ([0, 13, 0], ["north", "east"]),
        ([0, 13, 12], ["south", "east"]),
        ([12, 13, 12], ["south", "west"]),
        ([12, 13, 0], ["north", "west"]),
    ] {
        d.set(at, d.p.joined(d.ctx, sides));
    }
    let (nsw, nse) = (d.p.nsw, d.p.nse);
    for z in (3..=9).step_by(2) {
        d.boxed([1, 7, z, 1, 8, z], nsw);
        d.boxed([11, 7, z, 11, 8, z], nse);
    }
}

/// The cross-shaped floor under both halls, with its supports.
fn foundation(d: &mut Draw<'_, '_>) {
    d.bricks(&[
        [4, 2, 0, 8, 2, 12],
        [0, 2, 4, 12, 2, 8],
        [4, 0, 0, 8, 1, 3],
        [4, 0, 9, 8, 1, 12],
        [0, 0, 4, 3, 1, 8],
        [9, 0, 4, 12, 1, 8],
    ]);
    d.pillars([4, 0, 8, 2]);
    d.pillars([4, 10, 8, 12]);
    d.pillars([0, 4, 2, 8]);
    d.pillars([10, 4, 12, 8]);
}

/// `CastleEntrance.postProcess`.
pub(super) fn entrance(d: &mut Draw<'_, '_>) {
    shell(d, true);
    foundation(d);
    d.bricks(&[[5, 5, 5, 7, 5, 7]]);
    d.air(&[[6, 1, 6, 6, 4, 6]]);
    d.set([6, 0, 6], d.p.bricks);
    d.set([6, 5, 6], d.p.lava);
}

/// `CastleStalkRoom.postProcess`.
pub(super) fn stalk_room(d: &mut Draw<'_, '_>) {
    shell(d, false);
    staircase(d);
    wart_beds(d);
    foundation(d);
}

/// The stairs up to the doorway on the upper floor.
fn staircase(d: &mut Draw<'_, '_>) {
    let north = d
        .ctx
        .region
        .shared
        .registry
        .with(d.p.stairs, "facing", "north");
    for i in 0..=6 {
        let z = i + 4;
        for x in 5..=7 {
            d.set([x, 5 + i, z], north);
        }
        if (5..=8).contains(&z) {
            d.bricks(&[[5, 5, z, 7, i + 4, z]]);
        } else if (9..=10).contains(&z) {
            d.bricks(&[[5, 8, z, 7, i + 4, z]]);
        }
        if i >= 1 {
            d.air(&[[5, 6 + i, z, 7, 9 + i, z]]);
        }
    }
    for x in 5..=7 {
        d.set([x, 12, 11], north);
    }
    let (nse, nsw) = (d.p.nse, d.p.nsw);
    d.boxed([5, 6, 7, 5, 7, 7], nse);
    d.boxed([7, 6, 7, 7, 7, 7], nsw);
    d.air(&[[5, 13, 12, 7, 13, 12]]);
}

/// The two beds of nether wart with their rims.
fn wart_beds(d: &mut Draw<'_, '_>) {
    d.bricks(&[
        [2, 5, 2, 3, 5, 3],
        [2, 5, 9, 3, 5, 10],
        [2, 5, 4, 2, 5, 8],
        [9, 5, 2, 10, 5, 3],
        [9, 5, 9, 10, 5, 10],
        [10, 5, 4, 10, 5, 8],
    ]);
    let registry = &d.ctx.region.shared.registry;
    let east = registry.with(d.p.stairs, "facing", "east");
    let west = registry.with(d.p.stairs, "facing", "west");
    for (x, state) in [(4, west), (8, east)] {
        for z in [2, 3, 9, 10] {
            d.set([x, 5, z], state);
        }
    }
    let (soil, wart) = (d.p.soul_sand, d.p.wart);
    for x in [3, 8] {
        d.boxed([x, 4, 4, x + 1, 4, 8], soil);
    }
    for x in [3, 8] {
        d.boxed([x, 5, 4, x + 1, 5, 8], wart);
    }
}
