//! Water and lava as vanilla's `FlowingFluid`, `LiquidBlock`, `WaterFluid` and `LavaFluid`
//! have them: the fluid that a block state holds, the values of each fluid, and the hooks that
//! `vanilla:blocks` answers with.

mod bubble;
mod bucket;
mod flow;
mod mix;
pub(crate) mod ray;
mod release;
mod shape;
mod slope;
mod sponge;

use orewyn_shared::world::behaviour::{BlockView, Pos, Side};
use orewyn_shared::world::game_rules::{LAVA_SOURCE_CONVERSION, WATER_SOURCE_CONVERSION};
use orewyn_shared::world::ticks::{Reaction, TickPriority};

use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, flag};

pub(crate) use bubble::Bubble;
pub(crate) use bucket::{bottle, dispense, use_item};
pub(crate) use mix::mixed;
pub(crate) use shape::Holds;

/// The horizontal sides in the order of vanilla's `Direction.Plane.HORIZONTAL`.
const HORIZONTAL: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];

/// Water or lava.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Water,
    Lava,
}

/// How one fluid flows. The numbers are vanilla's.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rules {
    /// Ticks between two ticks of the fluid.
    pub delay: u32,
    /// How far the fluid looks for a hole to flow to.
    pub slope: u32,
    /// How much of the amount one block of flow takes.
    pub drop: u8,
    /// Whether two sources next to a flow make it a source.
    pub converts: bool,
}

impl Kind {
    pub(crate) fn rules(self, view: &dyn BlockView) -> Rules {
        let (delay, slope, drop, conversion) = match self {
            Self::Water => (5, 4, 1, WATER_SOURCE_CONVERSION),
            Self::Lava if view.ultrawarm() => (10, 4, 1, LAVA_SOURCE_CONVERSION),
            Self::Lava => (30, 2, 2, LAVA_SOURCE_CONVERSION),
        };
        let converts = view.game_rules().bool(conversion);
        Rules {
            delay,
            slope,
            drop,
            converts,
        }
    }

    /// The block of the fluid.
    pub(crate) const fn block(self) -> &'static str {
        match self {
            Self::Water => "minecraft:water",
            Self::Lava => "minecraft:lava",
        }
    }
}

/// The fluid in a block state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fluid {
    pub kind: Kind,
    /// 1 to 8; 8 is full.
    pub amount: u8,
    pub falling: bool,
    pub source: bool,
}

impl Fluid {
    pub(crate) const fn source(kind: Kind) -> Self {
        Self {
            kind,
            amount: 8,
            falling: false,
            source: true,
        }
    }

    const fn flowing(kind: Kind, amount: u8, falling: bool) -> Self {
        Self {
            kind,
            amount,
            falling,
            source: false,
        }
    }

    /// The fluid of a state, if it has one.
    pub(crate) fn of(w: &World<'_>, state: State) -> Option<Self> {
        let flags = w.data.states.flags(state);
        if flags & flag::FLUID == 0 {
            return None;
        }
        Some(Self {
            kind: if flags & flag::LAVA == 0 {
                Kind::Water
            } else {
                Kind::Lava
            },
            amount: u8::try_from((flags >> flag::AMOUNT_SHIFT) & 0xF).unwrap_or(0),
            falling: flags & flag::FLUID_FALLING != 0,
            source: flags & flag::FLUID_SOURCE != 0,
        })
    }

    /// Vanilla's `getType`: the ID of the fluid, which its scheduled ticks name.
    pub(crate) const fn id(self) -> &'static str {
        match (self.kind, self.source) {
            (Kind::Water, true) => "minecraft:water",
            (Kind::Water, false) => "minecraft:flowing_water",
            (Kind::Lava, true) => "minecraft:lava",
            (Kind::Lava, false) => "minecraft:flowing_lava",
        }
    }

    /// Vanilla's `createLegacyBlock`: the state of the fluid's own block.
    pub(crate) fn state(self, w: &World<'_>) -> State {
        let level = if self.source {
            0
        } else {
            8 - self.amount.min(8) + if self.falling { 8 } else { 0 }
        };
        let block = w.data.states.default_state(self.kind.block());
        w.with(block.unwrap_or(w.data.air), "level", &level.to_string())
    }
}

/// Vanilla's scheduling of the fluid at `pos` after a change there or next to it.
pub(crate) fn tick_after_update(
    w: &World<'_>,
    pos: Pos,
    state: State,
) -> Option<(u32, TickPriority)> {
    let fluid = Fluid::of(w, state)?;
    // Lava that touches water turns to stone instead.
    if mixed(w, pos, state).is_some() {
        return None;
    }
    Some((fluid.kind.rules(w.view).delay, TickPriority::Normal))
}

/// Vanilla's `FlowingFluid.tick`.
pub(crate) fn tick(w: &World<'_>, pos: Pos, state: State) -> Reaction {
    flow::tick(w, pos, state)
}

/// What the block at `pos` does at once after it was `placed`, or after a change next to it.
pub(crate) fn changed(w: &World<'_>, pos: Pos, state: State, placed: bool) -> Vec<(Pos, State)> {
    match mixed(w, pos, state) {
        Some(stone) => vec![(pos, stone)],
        None => sponge::changed(w, pos, state, placed),
    }
}
