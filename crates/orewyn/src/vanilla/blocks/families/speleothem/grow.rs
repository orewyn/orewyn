//! Growth of speleothems by random ticks.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::{Kind, direction, holds, is_tip, made, starts};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, flag};

/// The chance in a million that a random tick grows a column: vanilla's 0.011377778.
const CHANCE: u32 = 11_378;
/// How far below a stalactite vanilla looks for the floor of a stalagmite.
const REACH: u32 = 10;

fn fluid(w: &World<'_>, state: State) -> bool {
    w.flag(state, flag::FLUID | flag::FLUID_SOURCE)
}

/// The tip of the column from `pos` toward `tip`, within `length` blocks.
fn find_tip(w: &World<'_>, name: &str, pos: Pos, tip: Side, length: u32) -> Option<Pos> {
    let mut at = pos;
    for _ in 0..length {
        let state = w.get(at);
        if is_tip(w, state, false) {
            return Some(at);
        }
        if direction(w, state) != Some(tip) || w.name(state) != name {
            return None;
        }
        at = tip.from(at);
    }
    is_tip(w, w.get(at), false).then_some(at)
}

/// Whether the tip at `pos` is a single one that points to `tip`.
fn unmerged_tip(w: &World<'_>, state: State, tip: Side) -> bool {
    is_tip(w, state, false) && direction(w, state) == Some(tip)
}

fn can_tip_grow(w: &World<'_>, pos: Pos, tip: Side) -> bool {
    let next = w.get(tip.from(pos));
    !fluid(w, next)
        && (next == w.data.air
            || unmerged_tip(w, next, tip.opposite()) && w.name(next) == w.name(w.get(pos)))
}

/// One block more at the end of the column at `pos` toward `tip`.
fn extend(w: &World<'_>, kind: Kind, pos: Pos, tip: Side, reaction: &mut Reaction) {
    let next = tip.from(pos);
    let there = w.get(next);
    if kind.merges && unmerged_tip(w, there, tip.opposite()) && w.name(there) == kind.name {
        let (ceiling, floor) = if tip == Side::Up {
            (next, pos)
        } else {
            (pos, next)
        };
        for (at, side) in [(ceiling, Side::Down), (floor, Side::Up)] {
            let state = made(w, kind, at, side, "tip_merge");
            reaction.blocks.extend(state.map(|s| (at, s)));
        }
    } else if there == w.data.air || w.water_source(next) {
        let state = made(w, kind, next, tip, "tip");
        reaction.blocks.extend(state.map(|s| (next, s)));
        narrow(w, pos, tip, reaction);
    }
}

/// What the column behind a new tip turns into: the old tip and the segment before it. The
/// neighbour updates would set the same.
fn narrow(w: &World<'_>, pos: Pos, tip: Side, reaction: &mut Reaction) {
    let old = w.get(pos);
    if direction(w, old) != Some(tip) {
        return;
    }
    reaction
        .blocks
        .push((pos, w.with(old, "thickness", "frustum")));
    let back = tip.opposite().from(pos);
    let before = w.get(back);
    if direction(w, before) == Some(tip) {
        let further = w.get(tip.opposite().from(back));
        let thickness = if direction(w, further) == Some(tip) {
            "middle"
        } else {
            "base"
        };
        reaction
            .blocks
            .push((back, w.with(before, "thickness", thickness)));
    }
}

/// Whether a drop, and so a new stalagmite, passes a block (`canDripThrough`).
pub(super) fn drips_through(w: &World<'_>, state: State) -> bool {
    let column = |min: f64, max: f64| min < 10.0 / 16.0 && max > 6.0 / 16.0;
    let blocked = || {
        let boxes = w.data.shapes.of(state);
        boxes
            .iter()
            .any(|b| column(b.min[0], b.max[0]) && column(b.min[2], b.max[2]))
    };
    state == w.data.air || !fluid(w, state) && !blocked()
}

/// Grows the stalagmite under the stalactite tip at `pos`, if there is a floor for one.
fn stalagmite(w: &World<'_>, kind: Kind, pos: Pos, reaction: &mut Reaction) {
    let mut at = pos;
    for _ in 0..REACH {
        at = Side::Down.from(at);
        let state = w.get(at);
        if fluid(w, state) {
            return;
        }
        if unmerged_tip(w, state, Side::Up) && can_tip_grow(w, at, Side::Up) {
            return extend(w, kind, at, Side::Up, reaction);
        }
        let below = Side::Down.from(at);
        if holds(w, kind.name, at, Side::Up) && !w.water_source(below) {
            return extend(w, kind, below, Side::Up, reaction);
        }
        if kind.name == super::DRIPSTONE.name && !drips_through(w, state) {
            return;
        }
    }
}

/// Whether the ceiling lets the stalactite that starts at `pos` grow.
fn fed(w: &World<'_>, kind: Kind, pos: Pos) -> bool {
    let above = Side::Up.from(pos);
    let ceiling = w.name(w.get(above)) == kind.grows_on;
    match kind.name {
        "minecraft:pointed_dripstone" => ceiling && w.water_source(Side::Up.from(above)),
        "minecraft:icicle" => ceiling && !super::melts(w, pos),
        _ => ceiling,
    }
}

/// `growStalactiteOrStalagmiteIfPossible`, behind vanilla's chance.
pub(super) fn grow(
    w: &World<'_>,
    kind: Kind,
    pos: Pos,
    state: State,
    random: &mut TickRandom,
    reaction: &mut Reaction,
) {
    let grows = random.next_below(1_000_000) < CHANCE;
    let stalactite = direction(w, state) == Some(Side::Down);
    if !grows || !stalactite || !starts(w, pos, state) || !fed(w, kind, pos) {
        return;
    }
    let Some(tip) = find_tip(w, kind.name, pos, Side::Down, kind.max_length) else {
        return;
    };
    let end = w.get(tip);
    let free = direction(w, end) == Some(Side::Down)
        && w.prop(end, "thickness") == "tip"
        && w.prop(end, "waterlogged") == "false";
    if !free || !can_tip_grow(w, tip, Side::Down) {
        return;
    }
    if kind.stalagmites && random.next_below(2) == 0 {
        stalagmite(w, kind, tip, reaction);
    } else {
        extend(w, kind, tip, Side::Down, reaction);
    }
}
