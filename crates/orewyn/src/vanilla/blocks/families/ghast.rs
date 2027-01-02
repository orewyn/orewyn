//! The dried ghast faces the player who places it.

use orewyn_shared::world::behaviour::Pos;

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::worldgen::features::State;

pub(crate) struct DriedGhast;

impl Family for DriedGhast {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        cx.facing(cx.look().opposite())
    }
}
