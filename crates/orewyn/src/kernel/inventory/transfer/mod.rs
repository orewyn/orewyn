//! The one way that items move between containers without a player: hoppers now, and droppers
//! and the crafter later
//! ([ADR i0612](../../../../../../docs/adr/i0612-one-item-transfer-module.md)).
//!
//! It reaches the world through [`Store`], so a running instance and the simulation that the
//! recorded cases run on move items with the same code.

mod holder;
mod hopper;
mod live;
mod sim;

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::container::{Kind, resolve};
use crate::kernel::chunks::WorldChunks;
use crate::model::item::{ContainerData, ItemData, ItemStack};

pub(crate) use hopper::Hoppers;
pub(crate) use sim::{contents, fill, tick as tick_simulated};

/// The world as items move through it.
pub(crate) trait Store {
    fn chunks(&mut self) -> Option<&mut WorldChunks>;

    fn items(&self) -> Arc<ItemData>;

    /// What the block entity at `pos` holds.
    fn read(&mut self, pos: Pos) -> ContainerData;

    /// Keeps the new contents and tells the comparators that read them.
    fn write(&mut self, pos: Pos, kind: Kind, data: &ContainerData);

    /// Offers each item stack that lies in the reach of the hopper at `pos` to `take`, which
    /// returns what is left of it, until one is taken in full. Returns whether one was.
    fn pick_up(
        &mut self,
        _pos: Pos,
        _take: &mut dyn FnMut(&mut Self, ItemStack) -> Option<ItemStack>,
    ) -> bool {
        false
    }

    /// The kind of the container at `pos`, and the positions of its slots: both halves of a
    /// large chest, the first half first. `None` for a block that items cannot move into.
    fn container(&mut self, pos: Pos) -> Option<(Kind, Vec<Pos>)> {
        let chunks = self.chunks()?;
        let found = resolve(chunks.registry()?, |at| chunks.state(at), pos)?;
        // A campfire has places but is no container.
        (found.0 != Kind::Campfire && found.0.entity().is_some()).then_some(found)
    }
}
