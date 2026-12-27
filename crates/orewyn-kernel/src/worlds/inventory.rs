//! Items as plugins read them and ask to change them (`host:inventory`): the item data, what
//! each player carries as of the start of the tick, and the containers of the readable chunks.

use std::sync::Arc;

use crate::model::MenuId;
use crate::model::item::{Carried, InventoryOp, ItemData, ItemStack, SlotStacks, SlotWrite};
use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::{BlockPos, ChunkPos};

mod publish;

use super::share::Limit;
use super::{Op, Sender, Worlds, lock_err};
use crate::kernel::inventory::container::resolve;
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
        Op::Inventory {
            op: InventoryOp::Set(w),
            ..
        }
        | Op::Container { slots: Some(w), .. } => writes(w),
        Op::Inventory {
            op: InventoryOp::Give(stacks),
            ..
        } => stacks.iter().map(|s| s.components.len()).sum(),
        _ => 0,
    }
}

impl Worlds {
    /// Sets what the instance knows about items.
    pub(crate) fn set_item_data(&self, data: Arc<ItemData>) {
        if let Ok(mut items) = self.items.write() {
            *items = data;
        }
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
        self.handles
            .resolve(player)
            .ok_or_else(|| "not a live player handle".to_owned())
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

    fn block_state(&self, world: &str, [x, y, z]: [i32; 3]) -> Option<u32> {
        self.blocks_at(world, &[[x, y, z]]).into_iter().next()?
    }

    /// The number of slots of the container at a position, and what they hold.
    ///
    /// # Errors
    ///
    /// A handle that is no world, a chunk that is not loaded, or a block that holds no items.
    pub fn container(&self, world: Handle, pos: [i32; 3]) -> Result<(u8, SlotStacks), String> {
        let (id, _) = self.row_of(world).ok_or("not a live world handle")?;
        let none = || "no container is there, or its chunk is not loaded".to_owned();
        let registry = (**self.registry.read().map_err(|_| lock_err())?).clone();
        let registry = registry.ok_or("this instance has no block registry")?;
        let (kind, at) = resolve(&registry, |p| self.block_state(&id, p), pos).ok_or_else(none)?;
        let (_, size) = kind
            .entity()
            .filter(|_| kind.has_screen())
            .ok_or_else(none)?;
        let data = self.item_data()?;
        let format = data
            .format
            .as_ref()
            .ok_or("this instance keeps no block entities")?;
        let mut slots = SlotStacks::new();
        let mut first = 0;
        for [x, y, z] in &at {
            let (x, y, z) = (*x, *y, *z);
            let held = self.with_chunk(&id, ChunkPos::of_block(x, z), |c| {
                let entity = c.block_entities.get(&BlockPos { x, y, z })?;
                Some(format.read(&data.table, &entity.nbt))
            });
            for (slot, stack) in held.map(|d| d.items).unwrap_or_default() {
                if slot < size {
                    slots.push((first + slot, Some(stack)));
                }
            }
            first = first.saturating_add(size);
        }
        Ok((first, slots))
    }

    fn push_items(&self, by: &Sender<'_>, op: Op) -> Result<(), String> {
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
        self.push_items(by, Op::Inventory { entity, op })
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

    /// Asks to set slots of a container at the end of the tick; `None` empties it.
    ///
    /// # Errors
    ///
    /// A handle that is no world, or too many changes in one tick.
    pub fn set_container(
        &self,
        shown: &Self,
        by: &Sender<'_>,
        world: Handle,
        pos: [i32; 3],
        slots: Option<SlotStacks>,
    ) -> Result<(), String> {
        // A container that cannot be read yet, such as one placed in this tick, was shown as
        // empty.
        let shown: Vec<(u8, ItemStack)> = shown
            .container(world, pos)
            .map(|(_, slots)| slots)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|(i, s)| Some((i, s?)))
            .collect();
        let (world, _) = self.row_of(world).ok_or("not a live world handle")?;
        let slots = slots.map(|slots| writes(slots, &shown));
        self.push_items(by, Op::Container { world, pos, slots })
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
