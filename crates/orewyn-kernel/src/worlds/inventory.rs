//! Items as plugins read them and ask to change them (`host:inventory`): the item data, what
//! each player carries as of the start of the tick, and the containers of the readable chunks.

use std::sync::Arc;

use crate::model::MenuId;
use crate::model::item::{Carried, InventoryOp, ItemData, ItemStack, SlotStacks, SlotWrite};
use orewyn_contracts::contracts::Handle;

mod containers;
mod publish;

use super::share::Limit;
use super::{Op, Sender, Worlds, lock_err};
use crate::kernel::store::EntityId;

/// What each player carries.
pub(super) type Snapshot = imbl::OrdMap<EntityId, Carried>;
pub(super) type Menus = imbl::OrdMap<EntityId, (MenuId, Vec<(u8, ItemStack)>)>;

/// The most changes of inventories and containers of one plugin that wait for a tick.
const MAX_WAITING: usize = 4096;
/// The most component bytes that those changes hold together.
const MAX_WAITING_BYTES: usize = 4 << 20;

/// The component bytes of the new stacks of a change.
fn component_bytes(op: &Op) -> usize {
    let writes = |w: &[SlotWrite]| {
        let stacks = w.iter().filter_map(|w| w.stack.as_ref());
        stacks.map(|s| s.components.len()).sum()
    };
    match op {
        Op::Inventory(_, InventoryOp::Set(w)) | Op::Container { slots: Some(w), .. } => writes(w),
        Op::Inventory(_, InventoryOp::Give(stacks, _)) => {
            stacks.iter().map(|s| s.components.len()).sum()
        }
        Op::ItemSlots(call) => call.component_bytes(),
        _ => 0,
    }
}

impl Worlds {
    /// Sets what the instance knows about items.
    pub(crate) fn set_item_data(&self, data: Arc<ItemData>) {
        self.items.set(data);
    }

    /// What the instance knows about items.
    ///
    /// # Errors
    ///
    /// When the world service cannot be reached.
    pub fn item_data(&self) -> Result<Arc<ItemData>, String> {
        self.items
            .read()
            .map(|i| Arc::clone(&**i))
            .map_err(|_| lock_err())
    }

    fn live_player(&self, player: Handle) -> Result<EntityId, String> {
        self.client(player)?;
        self.player(player)
    }

    /// What a player carried at the start of this tick.
    ///
    /// # Errors
    ///
    /// A stale handle.
    pub fn carried(&self, player: Handle) -> Result<Carried, String> {
        let entity = self.live_player(player)?;
        let carried = self.carried.read().map_err(|_| lock_err())?;
        Ok(carried.get(&entity).cloned().unwrap_or_default())
    }

    /// What lies in the open slots of this menu, if the player has it open.
    ///
    /// # Errors
    ///
    /// A stale handle.
    pub fn menu_slots(
        &self,
        player: Handle,
        menu: &MenuId,
    ) -> Result<Vec<(u8, ItemStack)>, String> {
        let entity = self.live_player(player)?;
        let menus = self.menus.read().map_err(|_| lock_err())?;
        let held = menus.get(&entity).filter(|held| held.0 == *menu);
        Ok(held.map(|held| held.1.clone()).unwrap_or_default())
    }

    pub(crate) fn push_items(&self, by: &Sender<'_>, op: Op) -> Result<(), String> {
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let (count, used) = q.share.used(by.plugin, Limit::Items);
        let added = component_bytes(&op);
        let bytes = used + added;
        if count >= MAX_WAITING || bytes > MAX_WAITING_BYTES {
            return Err(format!(
                "a plugin changes inventories and containers at most {MAX_WAITING} times in one tick, with {MAX_WAITING_BYTES} bytes of components"
            ));
        }
        q.share.record(by.plugin, Limit::Items, 1, added);
        Self::push_locked(&mut q, by, op);
        Ok(())
    }

    /// Asks for a change of what a player carries, at the end of the tick.
    ///
    /// # Errors
    ///
    /// A stale handle, or too many changes in one tick.
    pub fn inventory_op(
        &self,
        by: &Sender<'_>,
        player: Handle,
        op: InventoryOp,
    ) -> Result<(), String> {
        let entity = self.live_player(player)?;
        self.push_items(by, Op::Inventory(entity, op))
    }

    /// Asks to set slots of a player at the end of the tick. A slot is left as it is when
    /// it no longer holds what `shown`, the view of the call, shows in it.
    ///
    /// # Errors
    ///
    /// A stale handle, or too many changes in one tick.
    pub fn set_slots(
        &self,
        shown: &Self,
        by: &Sender<'_>,
        player: Handle,
        slots: SlotStacks,
    ) -> Result<(), String> {
        // Empty for a player who joined after a kept view.
        let shown = shown.carried(player).map(|c| c.slots).unwrap_or_default();
        self.inventory_op(by, player, InventoryOp::Set(writes(slots, &shown)))
    }
}

/// Each new content with what the plugin was shown in its slot.
fn writes(slots: SlotStacks, shown: &[(u8, ItemStack)]) -> Vec<SlotWrite> {
    slots
        .into_iter()
        .map(|(slot, stack)| SlotWrite {
            slot,
            stack,
            seen: shown.iter().find(|s| s.0 == slot).map(|s| s.1.clone()),
        })
        .collect()
}
