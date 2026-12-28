//! A plugin's move of a loose item into a container.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{Pos, Side};
use uuid::Uuid;

use super::super::holder::Holder;
use super::super::hopper::received;
use super::Running;
use crate::kernel::inventory::container::Kind;
use crate::kernel::tick::State;

impl State {
    /// Moves what fits of the loose item `uuid` into the container at `pos`, as a hopper takes
    /// it: what is left stays lying.
    pub(crate) fn move_loose_into(&mut self, world: &str, uuid: Uuid, pos: Pos) {
        let Some((id, stack)) = self.loose_stack(world, uuid) else {
            return;
        };
        let items = Arc::clone(&self.inventories.data);
        let mut store = Running {
            state: self,
            world,
            items,
        };
        let Some(mut into) = Holder::at(&mut store, pos) else {
            return;
        };
        let was_empty = into.is_empty();
        let count = stack.count;
        let left = into.add(stack, Side::Up).map_or(0, |s| s.count);
        if left == count {
            return;
        }
        if was_empty && into.kind == Kind::Hopper {
            received(&mut store, pos, false);
        }
        into.save(&mut store);
        store.state.leave_loose(id, left);
    }
}
