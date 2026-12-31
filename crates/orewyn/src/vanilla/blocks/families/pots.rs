//! How a decorated pot is placed.

use orewyn_shared::world::behaviour::Pos;

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::worldgen::features::State;

/// A decorated pot faces the way that who places it looks.
pub(crate) struct DecoratedPot;

impl Family for DecoratedPot {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        cx.facing(cx.look())
    }
}
