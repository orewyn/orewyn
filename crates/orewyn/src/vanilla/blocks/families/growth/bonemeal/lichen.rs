//! Bone meal on glow lichen: it spreads one face to a neighbour (`MultifaceSpreader`).

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::families::growth::{Cx, Dice, side_name};

const SIDES: [Side; 6] = [
    Side::Down,
    Side::Up,
    Side::North,
    Side::South,
    Side::West,
    Side::East,
];

const fn axis(side: Side) -> u8 {
    match side {
        Side::Down | Side::Up => 0,
        Side::North | Side::South => 1,
        Side::West | Side::East => 2,
    }
}

/// Every face that the lichen can reach from one of its own in one step, the first of the three
/// ways that works for each pair: on the same block, along the surface, around the corner.
fn targets(cx: Cx<'_>) -> Vec<(Pos, Side)> {
    let has = |side| cx.w.prop(cx.state, side_name(side)) == "true";
    let mut out = Vec::new();
    for from in SIDES.into_iter().filter(|s| has(*s)) {
        for toward in SIDES {
            if axis(toward) == axis(from) || has(toward) {
                continue;
            }
            let along = toward.from(cx.pos);
            let ways = [
                (cx.pos, toward),
                (along, from),
                (from.from(along), toward.opposite()),
            ];
            out.extend(ways.into_iter().find(|(pos, face)| takes(cx, *pos, *face)));
        }
    }
    out
}

/// Whether a face of lichen can be put on `face` of the block at `pos`.
fn takes(cx: Cx<'_>, pos: Pos, face: Side) -> bool {
    let Some(old) = cx.w.view.state(pos) else {
        return false;
    };
    let free = if cx.w.same_block(old, cx.state) {
        cx.w.prop(old, side_name(face)) != "true"
    } else {
        cx.empty(pos) || cx.w.water_source(pos)
    };
    free && cx.w.sturdy_at(pos, face)
}

pub(super) fn lichen(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    let (pos, face) = dice.pick(&targets(cx))?;
    let old = cx.at(pos);
    let base = if cx.w.same_block(old, cx.state) {
        old
    } else {
        let new = cx.default_of("minecraft:glow_lichen");
        let wet = if cx.w.water_source(pos) {
            "true"
        } else {
            "false"
        };
        cx.w.with(new, "waterlogged", wet)
    };
    Some(cx.grow(vec![(pos, cx.w.with(base, side_name(face), "true"))]))
}
