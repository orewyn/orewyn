//! The plants and ground covers with rules of their own.

mod bamboo;
mod chorus;
mod coral;
mod cover;
mod dripleaf;
mod moss;

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority};

pub(crate) use bamboo::{
    Sapling as BambooSapling, Stalk as BambooStalk, supported as bamboo_stands,
};
pub(crate) use chorus::{ChorusFlower, ChorusPlant};
pub(crate) use coral::Coral;
pub(crate) use cover::{HugeMushroom, Petals, lily_pad};
pub(crate) use dripleaf::{BigDripleaf, BigDripleafStem};
pub(crate) use moss::{HangingMoss, MossCarpet};

use crate::vanilla::blocks::level::World;

/// The tick after which a block that lost its support breaks.
fn breaks_soon(holds: bool) -> Option<(u32, TickPriority)> {
    (!holds).then_some((1, TickPriority::Normal))
}

/// The tick of such a block: it breaks into its drops if it still has no support.
fn broken(holds: bool, pos: Pos) -> Reaction {
    Reaction {
        breaks: if holds { Vec::new() } else { vec![pos] },
        ..Reaction::default()
    }
}

/// The name of the block beside `pos`, on `side`.
fn name_at<'a>(w: &'a World<'_>, pos: Pos, side: Side) -> &'a str {
    w.name(w.get(side.from(pos)))
}
