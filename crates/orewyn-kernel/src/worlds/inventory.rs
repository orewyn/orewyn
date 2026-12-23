//! Items as plugins read them and ask to change them (`host:inventory`): the item data, what
//! each player carries as of the start of the tick, and the containers of the readable chunks.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_contracts::Handle;
use orewyn_model::item::{Carried, InventoryOp, ItemData, ItemStack, SlotStacks, SlotWrite};
use orewyn_world::{BlockPos, ChunkPos};

use super::{Op, Sender, Worlds, lock_err};
use crate::inventory::container::resolve;
use crate::store::EntityId;

/// What each player carries.
pub(super) type Snapshot = BTreeMap<EntityId, Carried>;

/// The most changes of inventories and containers of one plugin that wait for a tick.
const MAX_WAITING: usize = 4096;

/// Whether the published row says what the player holds. The stacks are compared by what
/// makes them differ, so a tick without a change copies nothing.
fn same<'a>(row: &Carried, selected: u8, now: impl Iterator<Item = (u8, &'a ItemStack)>) -> bool {
    let old = row.slots.iter().map(|(slot, s)| (*slot, s));
    row.selected == selected
        && old.map(|(i, s)| (i, s.kind.id, s.count, s.damage, &s.components))
            .eq(now.map(|(i, s)| (i, s.kind.id, s.count, s.damage, &s.components)))
}

/// Replaces the row of a player, if it changed.
fn update<'a>(
    carried: &mut Snapshot,
    entity: EntityId,
    selected: u8,
    held: impl Iterator<Item = (u8, &'a ItemStack)> + Clone,
) {
    if carried
        .get(&entity)
        .is_some_and(|row| same(row, selected, held.clone()))
    {
        return;
    }
    let slots = held.map(|(i, s)| (i, s.clone())).collect();
    carried.insert(entity, Carried { slots, selected });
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
            .map(|i| Arc::clone(&i))
            .map_err(|_| lock_err())
    }

    /// Brings what plugins read of inventories up to date, and forgets players who left.
    pub(crate) fn publish_carried<'a, I>(&self, players: impl Iterator<Item = (EntityId, u8, I)>)
    where
        I: Iterator<Item = (u8, &'a ItemStack)> + Clone,
    {
        let Ok(mut carried) = self.carried.write() else {
            return;
        };
        let mut left: std::collections::BTreeSet<EntityId> = carried.keys().copied().collect();
        for (entity, selected, held) in players {
            left.remove(&entity);
            update(&mut carried, entity, selected, held);
        }
        for gone in left {
            carried.remove(&gone);
        }
    }

    /// The same for one player.
    pub(crate) fn publish_carried_of<'a>(
        &self,
        entity: EntityId,
        selected: u8,
        held: impl Iterator<Item = (u8, &'a ItemStack)> + Clone,
    ) {
        if let Ok(mut carried) = self.carried.write() {
            update(&mut carried, entity, selected, held);
        }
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
        let registry = self.registry.read().map_err(|_| lock_err())?.clone();
        let registry = registry.ok_or("this instance has no block registry")?;
        let (kind, at) =
            resolve(&registry, |p| self.block_state(&id, p), pos).ok_or_else(none)?;
        let (_, size) = kind.entity().filter(|_| kind.has_screen()).ok_or_else(none)?;
        let data = self.item_data()?;
        let format = data.format.as_ref().ok_or("this instance keeps no block entities")?;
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
        let waiting = q
            .ops
            .iter()
            .filter(|(k, op)| {
                k.0 == by.plugin && matches!(op, Op::Inventory { .. } | Op::Container { .. })
            })
            .count();
        if waiting >= MAX_WAITING {
            return Err(format!(
                "a plugin changes inventories and containers at most {MAX_WAITING} times in one tick"
            ));
        }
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

    /// Asks to set slots of a player at the end of the tick.
    ///
    /// # Errors
    ///
    /// A stale handle, or too many changes in one tick.
    pub fn set_slots(
        &self,
        by: &Sender<'_>,
        player: Handle,
        slots: SlotStacks,
    ) -> Result<(), String> {
        let shown = self.carried(player)?.slots;
        self.inventory_op(by, player, InventoryOp::Set(writes(slots, &shown)))
    }

    /// Asks to set slots of a container at the end of the tick; `None` empties it.
    ///
    /// # Errors
    ///
    /// A handle that is no world, or too many changes in one tick.
    pub fn set_container(
        &self,
        by: &Sender<'_>,
        world: Handle,
        pos: [i32; 3],
        slots: Option<SlotStacks>,
    ) -> Result<(), String> {
        // A container that cannot be read yet, such as one placed in this tick, was shown as
        // empty.
        let shown: Vec<(u8, ItemStack)> = self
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
