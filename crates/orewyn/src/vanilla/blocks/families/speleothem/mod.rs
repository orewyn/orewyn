//! Pointed dripstone, icicles and sulfur spikes: vanilla's `SpeleothemBlock`. A column hangs
//! from a ceiling or stands on a floor, narrows to its tip, falls, grows and, for dripstone,
//! drips into cauldrons.

mod drip;
mod fall;
mod grow;

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

/// What sets the three blocks apart.
#[derive(Clone, Copy)]
struct Kind {
    name: &'static str,
    /// The block above a column that lets it grow.
    grows_on: &'static str,
    /// How long growth can make a column.
    max_length: u32,
    /// Whether it grows upward from the floor below.
    stalagmites: bool,
    /// Whether two tips that meet join.
    merges: bool,
    /// The level event of a falling one that breaks.
    landing: i32,
}

const DRIPSTONE: Kind = Kind {
    name: "minecraft:pointed_dripstone",
    grows_on: "minecraft:dripstone_block",
    max_length: 7,
    stalagmites: true,
    merges: true,
    landing: 1045,
};

const SPIKE: Kind = Kind {
    name: "minecraft:sulfur_spike",
    grows_on: "minecraft:sulfur",
    max_length: 2,
    stalagmites: true,
    merges: true,
    landing: 1052,
};

const ICICLE: Kind = Kind {
    name: "minecraft:icicle",
    grows_on: "minecraft:packed_ice",
    max_length: 4,
    stalagmites: false,
    merges: false,
    landing: 1055,
};

pub(crate) use drip::dripping;
pub(crate) use fall::land;
use fall::{fall, melt, melts};

pub(crate) struct Speleothem;

fn kind(w: &World<'_>, state: State) -> Kind {
    match w.name(state) {
        "minecraft:sulfur_spike" => SPIKE,
        "minecraft:icicle" => ICICLE,
        _ => DRIPSTONE,
    }
}

/// The side that the tip of a speleothem points to; `None` for another block.
fn direction(w: &World<'_>, state: State) -> Option<Side> {
    if !w.is(state, "SpeleothemBlock") {
        return None;
    }
    match w.prop(state, "vertical_direction") {
        "up" => Some(Side::Up),
        "down" => Some(Side::Down),
        _ => None,
    }
}

/// Whether the state is a tip, with `merged` whether a joined tip counts.
fn is_tip(w: &World<'_>, state: State, merged: bool) -> bool {
    let thickness = w.prop(state, "thickness");
    direction(w, state).is_some() && (thickness == "tip" || merged && thickness == "tip_merge")
}

/// Whether the block at `pos` can point toward `tip`: a sturdy face or its own block behind.
fn holds(w: &World<'_>, name: &str, pos: Pos, tip: Side) -> bool {
    let behind = w.get(tip.opposite().from(pos));
    w.sturdy(behind, tip) || direction(w, behind) == Some(tip) && w.name(behind) == name
}

/// `calculateSpeleothemThickness`.
fn thickness(w: &World<'_>, name: &str, pos: Pos, tip: Side, merge: bool) -> &'static str {
    let back = tip.opposite();
    let ahead = w.get(tip.from(pos));
    if direction(w, ahead) == Some(back) && w.name(ahead) == name {
        let joined = merge || w.prop(ahead, "thickness") == "tip_merge";
        return if joined { "tip_merge" } else { "tip" };
    }
    if direction(w, ahead) != Some(tip) {
        return "tip";
    }
    if is_tip(w, ahead, true) {
        return "frustum";
    }
    let behind = w.get(back.from(pos));
    if direction(w, behind) == Some(tip) {
        "middle"
    } else {
        "base"
    }
}

/// The state of a speleothem of `kind` at `pos`, as growth and merging set it.
fn made(w: &World<'_>, kind: Kind, pos: Pos, tip: Side, thickness: &str) -> Option<State> {
    let state = w.data.states.default_state(kind.name)?;
    let state = w.with(state, "vertical_direction", side_name(tip));
    let state = w.with(state, "thickness", thickness);
    let wet = if w.water_source(pos) { "true" } else { "false" };
    Some(w.with(state, "waterlogged", wet))
}

const fn side_name(side: Side) -> &'static str {
    match side {
        Side::Up => "up",
        _ => "down",
    }
}

/// Whether a column starts here: a stalactite or stalagmite with nothing of its own behind.
fn starts(w: &World<'_>, pos: Pos, state: State) -> bool {
    direction(w, state).is_some_and(|tip| {
        let behind = w.get(tip.opposite().from(pos));
        w.name(behind) != w.name(state)
    })
}

impl Family for Speleothem {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let state = cx.block()?;
        let name = cx.w.name(state);
        let wanted = if cx.pitch < 0.0 { Side::Down } else { Side::Up };
        let tip = [wanted, wanted.opposite()]
            .into_iter()
            .find(|&tip| holds(&cx.w, name, cx.pos, tip))?;
        let merge = !cx.sneaking;
        let thickness = thickness(&cx.w, name, cx.pos, tip, merge);
        let state = cx.w.with(state, "vertical_direction", side_name(tip));
        let mut state = cx.w.with(state, "thickness", thickness);
        if name == ICICLE.name && starts(&cx.w, cx.pos, state) {
            state = cx.w.with(state, "attached", "true");
        }
        Some(vec![(cx.pos, state)])
    }

    fn breaks_unsupported(&self) -> bool {
        false
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        direction(w, state).is_some_and(|tip| holds(w, w.name(state), pos, tip))
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        let Some(tip) = direction(w, state) else {
            return state;
        };
        let unsupported = side == tip.opposite() && !self.survives(w, pos, state);
        if !matches!(side, Side::Up | Side::Down) || unsupported {
            return state;
        }
        let merge = w.prop(state, "thickness") == "tip_merge";
        let thickness = thickness(w, w.name(state), pos, tip, merge);
        w.with(state, "thickness", thickness)
    }

    /// An unsupported stalactite waits two ticks to fall, a stalagmite one to break.
    fn tick_after_update(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
    ) -> Option<(u32, TickPriority)> {
        let delay = if direction(w, state) == Some(Side::Down) {
            2
        } else {
            1
        };
        (!self.survives(w, pos, state)).then_some((delay, TickPriority::Normal))
    }

    fn scheduled_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        _: &mut TickRandom,
    ) -> Reaction {
        match direction(w, state) {
            Some(Side::Up) if !self.survives(w, pos, state) => Reaction {
                breaks: vec![pos],
                ..Reaction::default()
            },
            Some(Side::Down) => fall(w, pos),
            _ => Reaction::default(),
        }
    }

    fn ticks_randomly(&self) -> bool {
        true
    }

    fn random_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        random: &mut TickRandom,
    ) -> Reaction {
        let kind = kind(w, state);
        if kind.name == ICICLE.name && !starts(w, pos, state) && melts(w, pos) {
            return melt(w, pos, state);
        }
        let mut reaction = if kind.name == DRIPSTONE.name {
            drip::transfer(w, pos, state, random)
        } else {
            Reaction::default()
        };
        grow::grow(w, kind, pos, state, random, &mut reaction);
        reaction
    }
}
