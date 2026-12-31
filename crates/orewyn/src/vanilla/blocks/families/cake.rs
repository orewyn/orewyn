//! Cakes and candle cakes: they stand on a solid block, as in vanilla.

use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::Family;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, flag};

pub(crate) struct Cake;

impl Family for Cake {
    fn survives(&self, w: &World<'_>, pos: Pos, _state: State) -> bool {
        w.flag(w.get(Side::Down.from(pos)), flag::SOLID)
    }
}
