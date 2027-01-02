//! Blocks without a support rule of their own family that break, or turn to dirt, a tick after
//! what held them went: sugar cane, cactus, farmland and paths.

use orewyn_shared::world::behaviour::{Effect, Pos, Side};
use orewyn_shared::world::ticks::{Cause, Change, Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::families::fluid::Fluid;
use crate::vanilla::blocks::family::Family;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, flag};

/// The block at `pos` breaks by its tick: as vanilla breaks it, which players see and hear and
/// which leaves the fluid of the block.
pub(crate) fn destroyed(w: &World<'_>, pos: Pos, state: State) -> Reaction {
    let left = Fluid::of(w, state).map_or(w.data.air, |f| f.state(w));
    let effect = Effect::broken(state).map(|e| (pos, e));
    Reaction {
        blocks: vec![(pos, left)],
        effects: effect.into_iter().collect(),
        ..Reaction::default()
    }
}

/// For a block that stays until a tick after `survives` no longer lets it, and then breaks.
macro_rules! breaks_when_unheld {
    () => {
        fn breaks_unsupported(&self) -> bool {
            false
        }

        fn tick_after_update(
            &self,
            w: &World<'_>,
            pos: Pos,
            state: State,
        ) -> Option<(u32, TickPriority)> {
            (!self.survives(w, pos, state)).then_some((1, TickPriority::Normal))
        }

        fn scheduled_tick(
            &self,
            w: &World<'_>,
            pos: Pos,
            state: State,
            _: &mut TickRandom,
        ) -> Reaction {
            if self.survives(w, pos, state) {
                Reaction::default()
            } else {
                $crate::vanilla::blocks::families::by_tick::destroyed(w, pos, state)
            }
        }
    };
}
pub(crate) use breaks_when_unheld;

/// Sugar cane and cactus, which break with what they stand on.
pub(crate) struct Column;

impl Family for Column {
    breaks_when_unheld!();
}

/// Farmland and paths, which a solid block on top turns to dirt.
pub(crate) struct Tilled {
    /// Whether the block above the one at `pos` lets it stay.
    pub kept: fn(&World<'_>, State) -> bool,
}

/// Farmland stays under what the tag `maintains_farmland` holds.
pub(crate) const FARMLAND: Tilled = Tilled {
    kept: |w, above| w.tagged(above, "maintains_farmland"),
};

/// A path stays under a fence gate.
pub(crate) const PATH: Tilled = Tilled {
    kept: |w, above| w.is(above, "FenceGateBlock"),
};

impl Tilled {
    fn covered(&self, w: &World<'_>, pos: Pos) -> bool {
        let above = w.get(Side::Up.from(pos));
        w.flag(above, flag::SOLID) && !(self.kept)(w, above)
    }
}

impl Family for Tilled {
    fn breaks_unsupported(&self) -> bool {
        false
    }

    fn tick_after_update(&self, w: &World<'_>, pos: Pos, _: State) -> Option<(u32, TickPriority)> {
        self.covered(w, pos).then_some((1, TickPriority::Normal))
    }

    fn scheduled_tick(&self, w: &World<'_>, pos: Pos, _: State, _: &mut TickRandom) -> Reaction {
        let dirt = w.data.states.default_state("minecraft:dirt");
        let dirt = dirt.filter(|_| self.covered(w, pos));
        let fades = |dirt| Change {
            cause: Cause::Fade,
            from: pos,
            blocks: vec![(pos, dirt)],
        };
        Reaction {
            changes: dirt.map(fades).into_iter().collect(),
            ..Reaction::default()
        }
    }
}
