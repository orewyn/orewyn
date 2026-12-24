//! Vines spread sideways, up and down (`VineBlock.randomTick`).

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::game_rules::SPREAD_VINES;
use orewyn_shared::world::ticks::Reaction;

use super::{Cx, Dice, Growth, HORIZONTAL, off, side_name};
use crate::vanilla::worldgen::features::State;

/// Whether a vine can hold on to the block on `side` of `pos`.
fn holds(cx: Cx<'_>, pos: Pos, side: Side) -> bool {
    cx.w.sturdy_at(pos, side)
}

fn has(cx: Cx<'_>, state: State, side: Side) -> bool {
    cx.w.prop(state, side_name(side)) == "true"
}

fn with(cx: Cx<'_>, state: State, side: Side, on: bool) -> State {
    let value = if on { "true" } else { "false" };
    cx.w.with(state, side_name(side), value)
}

/// A new vine with one face.
fn one(cx: Cx<'_>, side: Side) -> State {
    with(cx, cx.default_of("minecraft:vine"), side, true)
}

/// At most 4 vines, this one included, in the 9 by 3 by 9 blocks around it.
fn may_spread(cx: Cx<'_>) -> bool {
    let mut found = 0;
    for dx in -4..=4 {
        for dy in -1..=1 {
            for dz in -4..=4 {
                if cx.w.same_block(cx.at(off(cx.pos, dx, dy, dz)), cx.state) {
                    found += 1;
                    if found > 4 {
                        return false;
                    }
                }
            }
        }
    }
    true
}

const fn clockwise(side: Side) -> Side {
    match side {
        Side::North => Side::East,
        Side::East => Side::South,
        Side::South => Side::West,
        _ => Side::North,
    }
}

/// Spreads toward a horizontal side that the vine has no face on: into air around a corner, or
/// onto the block there.
fn sideways(cx: Cx<'_>, dice: &mut Dice<'_>, toward: Side) -> Reaction {
    let place = toward.from(cx.pos);
    if !cx.empty(place) {
        if holds(cx, cx.pos, toward) {
            return cx.spread(vec![(cx.pos, with(cx, cx.state, toward, true))]);
        }
        return Reaction::default();
    }
    let turns = [clockwise(toward), clockwise(toward).opposite()];
    for turn in turns {
        if has(cx, cx.state, turn) && holds(cx, place, turn) {
            return cx.spread(vec![(place, one(cx, turn))]);
        }
    }
    let back = toward.opposite();
    for turn in turns {
        let around = turn.from(place);
        if has(cx, cx.state, turn) && cx.empty(around) && holds(cx, around, back) {
            return cx.spread(vec![(around, one(cx, back))]);
        }
    }
    if dice.chance(0.05) && holds(cx, place, Side::Up) {
        return cx.spread(vec![(place, one(cx, Side::Up))]);
    }
    Reaction::default()
}

/// Up: a face on the block above, or a copy of some faces into the air above.
fn upward(cx: Cx<'_>, dice: &mut Dice<'_>) -> Option<Reaction> {
    if holds(cx, cx.pos, Side::Up) {
        return Some(cx.spread(vec![(cx.pos, with(cx, cx.state, Side::Up, true))]));
    }
    let above = Side::Up.from(cx.pos);
    if !cx.empty(above) {
        return None;
    }
    if !may_spread(cx) {
        return Some(Reaction::default());
    }
    let mut next = cx.state;
    for side in HORIZONTAL {
        if dice.one_in(2) || !holds(cx, above, side) {
            next = with(cx, next, side, false);
        }
    }
    let attached = HORIZONTAL.iter().any(|s| has(cx, next, *s));
    Some(if attached {
        cx.spread(vec![(above, next)])
    } else {
        Reaction::default()
    })
}

/// Down: copies some faces into air or into the vine below.
fn downward(cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
    let below = Side::Down.from(cx.pos);
    let there = cx.at(below);
    if !cx.empty(below) && !cx.w.same_block(there, cx.state) {
        return Reaction::default();
    }
    let before = if cx.empty(below) {
        cx.default_of("minecraft:vine")
    } else {
        there
    };
    let mut after = before;
    for side in HORIZONTAL {
        if dice.one_in(2) && has(cx, cx.state, side) {
            after = with(cx, after, side, true);
        }
    }
    if before == after || !HORIZONTAL.iter().any(|s| has(cx, after, *s)) {
        return Reaction::default();
    }
    cx.spread(vec![(below, after)])
}

pub(crate) struct Vine;

impl Growth for Vine {
    fn random(&self, cx: Cx<'_>, dice: &mut Dice<'_>) -> Reaction {
        if !cx.w.view.game_rules().bool(SPREAD_VINES) || !dice.one_in(4) {
            return Reaction::default();
        }
        let sides = [
            Side::Down,
            Side::Up,
            Side::North,
            Side::South,
            Side::West,
            Side::East,
        ];
        let Some(toward) = dice.pick(&sides) else {
            return Reaction::default();
        };
        if !matches!(toward, Side::Down | Side::Up) && !has(cx, cx.state, toward) {
            return if may_spread(cx) {
                sideways(cx, dice, toward)
            } else {
                Reaction::default()
            };
        }
        if toward == Side::Up
            && let Some(done) = upward(cx, dice)
        {
            return done;
        }
        downward(cx, dice)
    }
}
