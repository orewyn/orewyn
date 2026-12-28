//! Vines spread sideways, up and down.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::game_rules::SPREAD_VINES;
use orewyn_shared::world::ticks::Reaction;

use super::spread::crowded;
use super::{Cx, Dice, Growth};
use crate::vanilla::blocks::look::{self, HORIZONTAL, ORDINAL};
use crate::vanilla::worldgen::features::State;

/// Whether a vine can hold on to the block on `side` of `pos`.
fn holds(cx: Cx<'_>, pos: Pos, side: Side) -> bool {
    cx.w.sturdy_at(pos, side)
}

fn has(cx: Cx<'_>, state: State, side: Side) -> bool {
    cx.w.prop(state, look::name(side)) == "true"
}

fn with(cx: Cx<'_>, state: State, side: Side, on: bool) -> State {
    cx.w.with_bool(state, look::name(side), on)
}

/// A new vine with one face.
fn one(cx: Cx<'_>, side: Side) -> State {
    with(cx, cx.default_of("minecraft:vine"), side, true)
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
    let turns = [look::clockwise(toward), look::clockwise(toward).opposite()];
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
    if crowded(cx) {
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
        let Some(toward) = dice.pick(&ORDINAL) else {
            return Reaction::default();
        };
        if !matches!(toward, Side::Down | Side::Up) && !has(cx, cx.state, toward) {
            return if crowded(cx) {
                Reaction::default()
            } else {
                sideways(cx, dice, toward)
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
