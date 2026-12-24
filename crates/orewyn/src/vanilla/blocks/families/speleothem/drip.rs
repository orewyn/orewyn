//! What drips from a dripstone stalactite: mud dries to clay, and a cauldron below fills.

use orewyn_shared::world::behaviour::{Effect, Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use super::{direction, is_tip, starts};
use crate::vanilla::blocks::families::cauldron::Fill;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, flag};

/// The chances in a million that a random tick moves water or lava.
const WATER_CHANCE: u32 = 175_781;
const LAVA_CHANCE: u32 = 58_594;
/// How far vanilla looks for the root of a column, its tip and the cauldron.
const SEARCH: u32 = 11;
/// The level event of a drop that does something.
const DRIPPED: i32 = 1504;

/// The block above the root of the stalactite at `pos`, which holds the drops.
fn source(w: &World<'_>, pos: Pos) -> Option<Pos> {
    let mut at = pos;
    for _ in 0..SEARCH {
        at = Side::Up.from(at);
        let state = w.get(at);
        if direction(w, state) != Some(Side::Down) {
            return Some(Side::Up.from(at));
        }
    }
    None
}

/// What the block at `at` feeds a stalactite, and whether it is mud.
fn fluid(w: &World<'_>, at: Pos) -> Option<(Fill, bool)> {
    let state = w.get(at);
    if w.name(state) == "minecraft:mud" && !w.view.ultrawarm() {
        return Some((Fill::Water, true));
    }
    if !w.flag(state, flag::FLUID_SOURCE) {
        return None;
    }
    let fill = if w.flag(state, flag::LAVA) {
        Fill::Lava
    } else {
        Fill::Water
    };
    Some((fill, false))
}

/// The tip of the stalactite that starts at `pos`.
fn tip(w: &World<'_>, pos: Pos) -> Option<Pos> {
    let mut at = pos;
    for _ in 0..=SEARCH {
        let state = w.get(at);
        if is_tip(w, state, false) {
            return Some(at);
        }
        if direction(w, state) != Some(Side::Down) {
            return None;
        }
        at = Side::Down.from(at);
    }
    None
}

/// What is dripping onto the cauldron at `pos`, from a stalactite above it.
pub(crate) fn dripping(w: &World<'_>, pos: Pos) -> Option<Fill> {
    let mut at = pos;
    for _ in 0..SEARCH {
        at = Side::Up.from(at);
        let state = w.get(at);
        if direction(w, state) == Some(Side::Down)
            && w.prop(state, "thickness") == "tip"
            && w.prop(state, "waterlogged") == "false"
        {
            return source(w, at).and_then(|s| fluid(w, s)).map(|f| f.0);
        }
        if !super::grow::drips_through(w, state) {
            return None;
        }
    }
    None
}

/// The first cauldron under the tip that takes `fill`, within reach of a drop.
fn cauldron(w: &World<'_>, tip: Pos, fill: Fill) -> Option<Pos> {
    let mut at = tip;
    for _ in 0..SEARCH {
        at = Side::Down.from(at);
        let state = w.get(at);
        if crate::vanilla::blocks::families::cauldron::takes(w, state, fill) {
            return Some(at);
        }
        if !super::grow::drips_through(w, state) {
            return None;
        }
    }
    None
}

/// `maybeTransferFluid`, on a random tick of the start of a stalactite.
pub(super) fn transfer(w: &World<'_>, pos: Pos, state: State, random: &mut TickRandom) -> Reaction {
    let roll = random.next_below(1_000_000);
    let nothing = Reaction::default();
    if roll >= WATER_CHANCE || direction(w, state) != Some(Side::Down) || !starts(w, pos, state) {
        return nothing;
    }
    let found = source(w, pos).and_then(|s| Some((s, fluid(w, s)?)));
    let Some((from, (fill, mud))) = found else {
        return nothing;
    };
    if fill == Fill::Lava && roll >= LAVA_CHANCE {
        return nothing;
    }
    let Some(tip) = tip(w, pos) else {
        return nothing;
    };
    let event = Effect::Level {
        event: DRIPPED,
        data: 0,
    };
    let mut reaction = Reaction::default();
    if mud {
        let clay = w.data.states.default_state("minecraft:clay");
        reaction.blocks.extend(clay.map(|c| (from, c)));
    } else {
        let Some(at) = cauldron(w, tip, fill) else {
            return nothing;
        };
        let delay = 50 + (tip[1] - at[1]).unsigned_abs();
        reaction.ticks.push((at, delay, TickPriority::Normal));
    }
    reaction.effects.push((tip, event));
    reaction
}
