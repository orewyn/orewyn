//! Vanilla's `FlowingFluid`: the tick of a fluid, what flows into a block, and where the fluid
//! spreads.

use orewyn_shared::world::behaviour::{BlockView, Pos, Side};
use orewyn_shared::world::game_rules::GameRules;
use orewyn_shared::world::ticks::{Cause, Change, Reaction};

use super::{Fluid, HORIZONTAL, Kind, Rules, shape};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, flag};

/// The horizontal sides in the order of vanilla's `Direction` enum.
pub(super) const HORIZONTAL_ORDINAL: [Side; 4] = [Side::North, Side::South, Side::West, Side::East];

/// The world as it is once the ticking block has its new state.
struct Overlay<'a> {
    view: &'a dyn BlockView,
    at: Pos,
    state: u32,
}

impl BlockView for Overlay<'_> {
    fn state(&self, pos: Pos) -> Option<u32> {
        if pos == self.at {
            return Some(self.state);
        }
        self.view.state(pos)
    }

    fn dimension_type(&self) -> &str {
        self.view.dimension_type()
    }

    fn game_rules(&self) -> GameRules {
        self.view.game_rules()
    }
}

/// The flow of one fluid.
pub(super) struct Flow<'a> {
    pub(super) w: World<'a>,
    pub(super) kind: Kind,
    pub(super) rules: Rules,
}

/// Vanilla's `FlowingFluid.tick`: a flow that is fed differently changes or dries up, and what
/// is left spreads.
pub(super) fn tick(w: &World<'_>, pos: Pos, state: State) -> Reaction {
    let mut reaction = Reaction::default();
    let Some(mut fluid) = Fluid::of(w, state) else {
        return reaction;
    };
    let flow = Flow::new(*w, fluid.kind);
    let mut here = state;
    if !fluid.source {
        match flow.new_fluid(pos, state) {
            None => {
                reaction.blocks.push((pos, w.data.air));
                return reaction;
            }
            Some(new) if new != fluid => {
                fluid = new;
                here = new.state(w);
                reaction.blocks.push((pos, here));
            }
            Some(_) => {}
        }
    }
    let overlay = Overlay {
        view: w.view,
        at: pos,
        state: here,
    };
    let after = Flow::new(
        World {
            data: w.data,
            view: &overlay,
        },
        fluid.kind,
    );
    after.spread(pos, here, fluid, &mut reaction.changes);
    reaction
}

impl<'a> Flow<'a> {
    fn new(w: World<'a>, kind: Kind) -> Self {
        Self {
            w,
            kind,
            rules: kind.rules(w.view),
        }
    }

    pub(super) fn get(&self, pos: Pos) -> State {
        self.w.get(pos)
    }

    /// The fluid of the flow's kind in a state.
    fn same(&self, state: State) -> Option<Fluid> {
        Fluid::of(&self.w, state).filter(|f| f.kind == self.kind)
    }

    /// Vanilla's `canMaybePassThrough`: the wall lets the fluid through, the block there can
    /// hold a fluid, and it is not a source of this one.
    pub(super) fn may_pass(&self, from: State, side: Side, to: State) -> bool {
        !self.same(to).is_some_and(|f| f.source)
            && shape::holds_any(&self.w, to)
            && shape::passes(&self.w, side, from, to)
    }

    /// Vanilla's `isWaterHole`: whether the fluid at `pos` can fall.
    pub(super) fn is_hole(&self, pos: Pos) -> bool {
        let state = self.get(pos);
        let below = self.get(Side::Down.from(pos));
        let flowing = Fluid::flowing(self.kind, 1, false);
        shape::passes(&self.w, Side::Down, state, below)
            && (self.same(below).is_some()
                || (shape::holds_any(&self.w, below) && shape::holds(&self.w, below, flowing)))
    }

    /// Vanilla's `getNewLiquid`: what flows into the block of `state` at `pos`.
    pub(super) fn new_fluid(&self, pos: Pos, state: State) -> Option<Fluid> {
        let (mut most, mut sources) = (0, 0);
        for side in HORIZONTAL {
            let there = self.get(side.from(pos));
            if let Some(f) = self.same(there)
                && shape::passes(&self.w, side, state, there)
            {
                sources += u32::from(f.source);
                most = most.max(f.amount);
            }
        }
        if sources >= 2 && self.rules.converts {
            let below = self.get(Side::Down.from(pos));
            if self.w.flag(below, flag::SOLID) || self.same(below).is_some_and(|f| f.source) {
                return Some(Fluid::source(self.kind));
            }
        }
        let above = self.get(Side::Up.from(pos));
        if self.same(above).is_some() && shape::passes(&self.w, Side::Up, state, above) {
            return Some(Fluid::flowing(self.kind, 8, true));
        }
        let amount = most.saturating_sub(self.rules.drop);
        (amount > 0).then(|| Fluid::flowing(self.kind, amount, false))
    }

    /// Vanilla's `canBeReplacedWith` of the fluid in `there`, for `fluid` coming toward `side`.
    pub(super) fn replaceable(&self, there: State, fluid: Fluid, side: Side) -> bool {
        match Fluid::of(&self.w, there) {
            None => true,
            Some(old) if old.kind == Kind::Water => side == Side::Down && fluid.kind != Kind::Water,
            Some(old) => old.amount >= 4 && fluid.kind == Kind::Water,
        }
    }

    /// Vanilla's `sourceNeighborCount`.
    fn sources_beside(&self, pos: Pos) -> usize {
        HORIZONTAL
            .into_iter()
            .filter(|side| {
                self.same(self.get(side.from(pos)))
                    .is_some_and(|f| f.source)
            })
            .count()
    }

    /// Vanilla's `spread`: down where it can, and to the sides where it cannot fall.
    fn spread(&self, pos: Pos, state: State, fluid: Fluid, out: &mut Vec<Change>) {
        let below = Side::Down.from(pos);
        let there = self.get(below);
        if self.may_pass(state, Side::Down, there)
            && let Some(new) = self.new_fluid(below, there)
            && self.replaceable(there, new, Side::Down)
            && shape::holds(&self.w, there, new)
        {
            self.spread_to(pos, Side::Down, new, out);
            if self.sources_beside(pos) >= 3 {
                self.spread_to_sides(pos, state, fluid, out);
            }
            return;
        }
        if fluid.source || !self.is_hole(pos) {
            self.spread_to_sides(pos, state, fluid, out);
        }
    }

    fn spread_to_sides(&self, pos: Pos, state: State, fluid: Fluid, out: &mut Vec<Change>) {
        let left = if fluid.falling {
            7
        } else {
            fluid.amount.saturating_sub(self.rules.drop)
        };
        if left == 0 {
            return;
        }
        for (side, new) in self.spread_sides(pos, state) {
            self.spread_to(pos, side, new, out);
        }
    }

    /// Vanilla's `spreadTo`, as a change that plugins can cancel. A block that the flow washes
    /// away is gone.
    // ponytail: no drops until there are items on the ground.
    fn spread_to(&self, from: Pos, side: Side, fluid: Fluid, out: &mut Vec<Change>) {
        let to = side.from(from);
        let there = self.get(to);
        let falls_into_water = fluid.kind == Kind::Lava
            && side == Side::Down
            && Fluid::of(&self.w, there).is_some_and(|f| f.kind == Kind::Water);
        let state = if falls_into_water {
            if !self.w.is(there, "LiquidBlock") {
                return;
            }
            self.w
                .data
                .states
                .default_state("minecraft:stone")
                .unwrap_or(there)
        } else if shape::waterloggable(&self.w, there) {
            self.w.with(there, "waterlogged", "true")
        } else {
            fluid.state(&self.w)
        };
        out.push(Change {
            cause: Cause::Flow,
            from,
            blocks: vec![(to, state)],
        });
    }
}
