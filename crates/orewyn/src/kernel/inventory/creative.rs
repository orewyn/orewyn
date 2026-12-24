//! The slots that a creative client fills itself.

use crate::model::CreativeItem;
use crate::model::item::ItemStack;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::OWN;

impl State {
    /// The only way an item comes from a client: a creative client filled a slot.
    pub(super) fn creative_slot(
        &mut self,
        player: EntityId,
        slot: i16,
        item: Option<&CreativeItem>,
    ) {
        if self.game_mode(player) != crate::model::GameMode::Creative {
            return self.show_window(player);
        }
        let stack = item.and_then(|c| {
            let kind = self.inventories.data.table.by_id(c.item)?;
            let count = u8::try_from(c.count.clamp(0, i32::from(kind.max_stack))).ok()?;
            let mut stack = ItemStack::new(kind, count)?;
            stack.damage = c.damage.min(kind.max_damage);
            if c.components.len() <= crate::model::item::MAX_COMPONENT_BYTES {
                stack.components = c.components.clone().into();
            }
            Some(stack)
        });
        // -1 is a drop into the world.
        if slot == -1 {
            // Vanilla throttles these too: a client makes them out of nothing.
            if let Some(stack) = stack
                && self.entities.drops.allow_creative(player, self.tick)
            {
                self.count_drop(player, &stack);
                self.throw_item(player, stack);
            }
            return;
        }
        let at = usize::try_from(slot).ok().filter(|s| (1..OWN).contains(s));
        if let Some(s) = at.and_then(|at| self.inventory(player).own.get_mut(at)) {
            *s = stack;
        }
    }
}
