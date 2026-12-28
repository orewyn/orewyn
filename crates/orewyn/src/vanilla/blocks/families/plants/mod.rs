//! The plants and ground covers with rules of their own.

// The support rules of a block that breaks by a tick of its own, once `Self::holds` says that
// nothing carries it.
macro_rules! breaks_by_tick {
    () => {
        fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
            Self::holds(w, pos)
        }

        fn breaks_unsupported(&self) -> bool {
            false
        }

        fn tick_after_update(
            &self,
            w: &World<'_>,
            pos: Pos,
            _: State,
        ) -> Option<(u32, TickPriority)> {
            (!Self::holds(w, pos)).then_some((1, TickPriority::Normal))
        }

        /// It breaks into its drops if it still has no support.
        fn scheduled_tick(
            &self,
            w: &World<'_>,
            pos: Pos,
            _: State,
            _: &mut TickRandom,
        ) -> Reaction {
            Reaction {
                breaks: (!Self::holds(w, pos)).then_some(pos).into_iter().collect(),
                ..Reaction::default()
            }
        }
    };
}

mod bamboo;
mod chorus;
mod coral;
mod cover;
mod dripleaf;
mod moss;

use orewyn_shared::world::behaviour::{Pos, Side};

pub(crate) use bamboo::{
    Sapling as BambooSapling, Stalk as BambooStalk, supported as bamboo_stands,
};
pub(crate) use chorus::{ChorusFlower, ChorusPlant};
pub(crate) use coral::Coral;
pub(crate) use cover::{HugeMushroom, Petals, lily_pad};
pub(crate) use dripleaf::{BigDripleaf, BigDripleafStem};
pub(crate) use moss::{HangingMoss, MossCarpet};

use crate::vanilla::blocks::level::World;

/// The name of the block beside `pos`, on `side`.
fn name_at<'a>(w: &'a World<'_>, pos: Pos, side: Side) -> &'a str {
    w.name(w.get(side.from(pos)))
}
