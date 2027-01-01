//! Beehives and bee nests face the player who places them. What a full one gives is a plugin's,
//! and the bees inside are the kernel's (`kernel/hives`).

use orewyn_shared::world::behaviour::Pos;

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::worldgen::features::State;

pub(crate) struct Beehive;

impl Family for Beehive {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        cx.facing(cx.look().opposite())
    }
}
