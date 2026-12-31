//! What a creative client puts into its inventory or drops out of nothing: the only way an
//! item comes from a client.

use crate::model::item::{ItemStack, keeps_components};
use crate::model::{CreativeItem, GameMode};

use crate::kernel::item_events::{DROP, DropFrom};
use crate::kernel::item_flow::Cause;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::OWN;

impl State {
    /// A creative client filled a slot, or dropped a stack with slot -1.
    pub(super) fn creative_slot(
        &mut self,
        player: EntityId,
        slot: i16,
        item: Option<&CreativeItem>,
    ) {
        let at = usize::try_from(slot).ok().filter(|s| (1..OWN).contains(s));
        // A client that moves a stack empties one slot and fills another, so both are
        // refused for a stack that cannot be kept: it stays where it is.
        let there = at.and_then(|at| self.inventory(player).own.get(at)?.clone());
        let refused = there
            .as_ref()
            .is_some_and(|s| !keeps_components(&s.components))
            || item.is_some_and(|c| !keeps_components(&c.components));
        if refused || self.game_mode(player) != GameMode::Creative {
            return self.show_window(player);
        }
        let stack = item.and_then(|c| self.creative_stack(c));
        if slot == -1 {
            // Vanilla throttles these too: a client makes them out of nothing.
            if let Some(stack) = stack
                && self.entities.drops.allow_creative(player, self.tick)
                && !self.hold_for_texts(player, None, &stack)
            {
                self.drop_creative(player, stack);
            }
            return;
        }
        let Some(at) = at else {
            return;
        };
        // What was asked about for this slot is not what the client has in it now.
        self.acts.supersede(player, at);
        // What leaves the slot is something that the server had given.
        if let Some(there) = there {
            self.remember_texts(player, &there);
        }
        if let Some(stack) = &stack
            && self.hold_for_texts(player, Some(at), stack)
        {
            return;
        }
        self.put_creative(player, at, stack);
    }

    fn creative_stack(&self, item: &CreativeItem) -> Option<ItemStack> {
        let kind = self.inventories.data.table.by_id(item.item)?;
        let count = u8::try_from(item.count.clamp(0, i32::from(kind.max_stack))).ok()?;
        let mut stack = ItemStack::new(kind, count)?;
        stack.damage = item.damage.min(kind.max_damage);
        stack.components = item.components.clone().into();
        Some(stack)
    }

    /// Sets a slot of the inventory to what the creative client holds there.
    pub(crate) fn put_creative(&mut self, player: EntityId, at: usize, stack: Option<ItemStack>) {
        self.player_flow(player, None, Cause::Creative);
        if let Some(slot) = self.inventory(player).own.get_mut(at) {
            *slot = stack;
        }
    }

    /// Throws a stack that a creative client made, unless a plugin is asked first.
    pub(crate) fn drop_creative(&mut self, player: EntityId, stack: ItemStack) {
        if self.watched(DROP) {
            let (item, count) = (stack.kind.name.clone(), stack.count);
            self.hold_drop(player, &item, count, DropFrom::Creative(stack));
        } else {
            self.count_drop(player, &stack);
            self.making(Cause::Creative, |st| st.throw_item(player, stack));
        }
    }
}
