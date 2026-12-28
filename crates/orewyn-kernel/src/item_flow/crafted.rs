//! The cause of what a craft makes and uses up.

use super::Cause;
use crate::kernel::inventory::click::{Grid, Slot};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

impl State {
    /// Names what a click crafted and what that took, for the flow of items.
    pub(crate) fn crafted_flow(
        &mut self,
        player: EntityId,
        taken: Option<&ItemStack>,
        grid: Option<&Grid>,
        before: &[Slot],
    ) {
        let (Some(made), Some(grid)) = (taken, grid) else {
            return;
        };
        self.player_flow(player, Some(&made.kind.name), Cause::Crafted);
        let inputs = before.iter().skip(grid.first).take(grid.make.inputs());
        for stack in inputs.filter_map(|s| s.stack.as_ref()) {
            self.player_flow(player, Some(&stack.kind.name), Cause::Crafted);
        }
    }
}
