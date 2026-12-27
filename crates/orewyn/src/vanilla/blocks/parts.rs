//! What a block no longer does by itself when `[plugins]` turns a part off. The
//! instance says which; this module knows nothing of plugins.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::families::growth::{self, Dice};
use super::families::{self, eyeblossom};
use super::family::family;
use super::{VanillaBlocks, weather};
use crate::vanilla::worldgen::features::flag;

/// The parts of vanilla survival that the blocks leave out. None by default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "five switches that are each on or off, in any combination"
)]
pub struct LeftOut {
    /// Crops, saplings, ice, snow and the rest that grows or decays.
    pub growth: bool,
    /// Fire spreading and lava setting fires.
    pub fire: bool,
    /// Copper ageing by itself.
    pub copper: bool,
    /// Frames that light and eyes that fill end portal frames.
    pub portals: bool,
    /// Shears and bottles that take the honey of a full hive.
    pub hives: bool,
}

/// The classes whose scheduled tick is growth or decay and not support.
const GROWING: &[&str] = &[
    "TurtleEggBlock",
    "SnifferEggBlock",
    "BaseCoralPlantTypeBlock",
    "CoralBlock",
    "DriedGhastBlock",
    "EyeblossomBlock",
    "AbstractCauldronBlock",
];

impl VanillaBlocks {
    /// Leaves out what the parts that are off would do.
    #[must_use]
    pub fn without(mut self, left_out: LeftOut) -> Self {
        self.left_out = left_out;
        self
    }

    pub(super) fn random_ticked(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        random: &mut TickRandom,
    ) -> Reaction {
        if self.data.states.has(state, flag::LAVA) {
            return if self.left_out.fire {
                Reaction::default()
            } else {
                families::fire::lava::tick(&self.world(view), pos, random)
            };
        }
        if self.lit_ore(state) {
            return self.put_out(view, pos, state);
        }
        let ages = self.known(state) && growth::is_ageing_copper(self.data.states.name(state));
        if (ages && self.left_out.copper) || (!ages && self.left_out.growth) {
            return Reaction::default();
        }
        if self.known(state) && eyeblossom::potted(&self.world(view), state) {
            return eyeblossom::turn_potted(&self.world(view), pos, state, random);
        }
        self.grow_or_age(view, pos, state, random)
    }

    /// Whether the scheduled tick of a state belongs to a part that is off.
    fn stilled(&self, state: u32) -> bool {
        let states = &self.data.states;
        let is = |class: &str| self.known(state) && states.is_class(state, class);
        (self.left_out.fire && is("FireBlock"))
            || (self.left_out.growth && GROWING.iter().any(|class| is(class)))
    }

    pub(super) fn scheduled_ticked(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        random: &mut TickRandom,
    ) -> Reaction {
        if self.stilled(state) {
            return Reaction::default();
        }
        if let Some((rules, cx)) = self.growth(view, pos, state) {
            return rules.scheduled(cx, &mut Dice(random));
        }
        let w = self.world(view);
        family(&w, state).scheduled_tick(&w, pos, state, random)
    }

    /// Ice and snow form and cauldrons fill, unless `vanilla:growth` is off.
    pub(super) fn weathered(
        &self,
        view: &dyn BlockView,
        top: Pos,
        random: &mut TickRandom,
    ) -> Reaction {
        if self.left_out.growth {
            return Reaction::default();
        }
        weather::tick(&self.world(view), top, random)
    }
}
