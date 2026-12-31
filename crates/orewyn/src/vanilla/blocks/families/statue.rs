//! Copper golem statues face the player who places them. The clicks on them are Fallow's.

use orewyn_shared::world::behaviour::Pos;

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::worldgen::features::State;

pub(crate) struct Statue;

impl Family for Statue {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        cx.facing(cx.look().opposite())
    }
}
