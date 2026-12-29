//! The loose stacks that a plugin takes from.

use uuid::Uuid;

use crate::kernel::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

impl State {
    /// The loose stack with `uuid` in a world, and its entity.
    pub(crate) fn loose_stack(&mut self, world: &str, uuid: Uuid) -> Option<(EntityId, ItemStack)> {
        let (id, entity) = self.entities.named(uuid)?;
        let stack = entity.loose.as_ref()?.item()?;
        (entity.world() == world).then(|| (id, stack.clone()))
    }

    /// Leaves `left` of a loose stack, or removes it.
    pub(crate) fn leave_loose(&mut self, id: EntityId, left: u8) {
        if left == 0 {
            self.remove_entity(id);
        } else {
            self.set_count(id, left);
        }
    }

    pub(super) fn take_loose(&mut self, world: &str, uuid: Uuid, count: u8) {
        if let Some((id, stack)) = self.loose_stack(world, uuid) {
            self.plugin_made(uuid);
            self.leave_loose(id, stack.count.saturating_sub(count));
        }
    }
}
