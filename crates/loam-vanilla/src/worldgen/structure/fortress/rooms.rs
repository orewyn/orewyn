//! The rooms along the bridges: the room crossing, the stairs room and the blaze spawner.

use super::draw::Draw;

/// `RoomCrossing.postProcess`.
pub(super) fn room_crossing(d: &mut Draw<'_, '_>) {
    d.bricks(&[[0, 0, 0, 6, 1, 6]]);
    d.air(&[[0, 2, 0, 6, 7, 6]]);
    d.bricks(&[
        [0, 2, 0, 1, 6, 0],
        [0, 2, 6, 1, 6, 6],
        [5, 2, 0, 6, 6, 0],
        [5, 2, 6, 6, 6, 6],
        [0, 2, 0, 0, 6, 1],
        [0, 2, 5, 0, 6, 6],
        [6, 2, 0, 6, 6, 1],
        [6, 2, 5, 6, 6, 6],
    ]);
    let (we, ns) = (d.p.we, d.p.ns);
    for z in [0, 6] {
        d.bricks(&[[2, 6, z, 4, 6, z]]);
        d.boxed([2, 5, z, 4, 5, z], we);
    }
    for x in [0, 6] {
        d.bricks(&[[x, 6, 2, x, 6, 4]]);
        d.boxed([x, 5, 2, x, 5, 4], ns);
    }
    d.pillars([0, 0, 6, 6]);
}

/// `StairsRoom.postProcess`.
pub(super) fn stairs_room(d: &mut Draw<'_, '_>) {
    d.bricks(&[[0, 0, 0, 6, 1, 6]]);
    d.air(&[[0, 2, 0, 6, 10, 6]]);
    d.bricks(&[
        [0, 2, 0, 1, 8, 0],
        [5, 2, 0, 6, 8, 0],
        [0, 2, 1, 0, 8, 6],
        [6, 2, 1, 6, 8, 6],
        [1, 2, 6, 5, 8, 6],
    ]);
    let (we, ns) = (d.p.we, d.p.ns);
    d.boxed([0, 3, 2, 0, 5, 4], ns);
    d.boxed([6, 3, 2, 6, 5, 2], ns);
    d.boxed([6, 3, 4, 6, 5, 4], ns);
    d.set([5, 2, 5], d.p.bricks);
    d.bricks(&[
        [4, 2, 5, 4, 3, 5],
        [3, 2, 5, 3, 4, 5],
        [2, 2, 5, 2, 5, 5],
        [1, 2, 5, 1, 6, 5],
        [1, 7, 1, 5, 7, 4],
    ]);
    d.air(&[[6, 8, 2, 6, 8, 4]]);
    d.bricks(&[[2, 6, 0, 4, 8, 0]]);
    d.boxed([2, 5, 0, 4, 5, 0], we);
    d.pillars([0, 0, 6, 6]);
}

/// `MonsterThrone.postProcess`.
pub(super) fn monster_throne(d: &mut Draw<'_, '_>) {
    d.air(&[[0, 2, 0, 6, 7, 7]]);
    d.bricks(&[
        [1, 0, 0, 5, 1, 7],
        [1, 2, 1, 5, 2, 7],
        [1, 3, 2, 5, 3, 7],
        [1, 4, 3, 5, 4, 7],
        [1, 2, 0, 1, 4, 2],
        [5, 2, 0, 5, 4, 2],
        [1, 5, 2, 1, 5, 3],
        [5, 5, 2, 5, 5, 3],
        [0, 5, 3, 0, 5, 8],
        [6, 5, 3, 6, 5, 8],
        [1, 5, 8, 5, 5, 8],
    ]);
    throne_fences(d);
    let at = d.frame.world([3, 5, 5]);
    if d.site.chunk_box.contains(at) {
        d.ctx.region.set(at[0], at[1], at[2], d.p.spawner);
        d.ctx.region.set_spawner_mob(at, "minecraft:blaze");
    }
    d.pillars([0, 0, 6, 6]);
}

/// The railing of the blaze spawner's platform.
fn throne_fences(d: &mut Draw<'_, '_>) {
    let (we, ns) = (d.p.we, d.p.ns);
    let single = |d: &Draw<'_, '_>, side| d.p.joined(d.ctx, [side, side]);
    let (west, east) = (single(d, "west"), single(d, "east"));
    let corner = |d: &Draw<'_, '_>, sides| d.p.joined(d.ctx, sides);
    d.set([1, 6, 3], west);
    d.set([5, 6, 3], east);
    d.set([0, 6, 3], corner(d, ["east", "north"]));
    d.set([6, 6, 3], corner(d, ["west", "north"]));
    d.boxed([0, 6, 4, 0, 6, 7], ns);
    d.boxed([6, 6, 4, 6, 6, 7], ns);
    d.set([0, 6, 8], corner(d, ["east", "south"]));
    d.set([6, 6, 8], corner(d, ["west", "south"]));
    d.boxed([1, 6, 8, 5, 6, 8], we);
    d.set([1, 7, 8], east);
    d.boxed([2, 7, 8, 4, 7, 8], we);
    d.set([5, 7, 8], west);
    d.set([2, 8, 8], east);
    d.set([3, 8, 8], we);
    d.set([4, 8, 8], west);
}
