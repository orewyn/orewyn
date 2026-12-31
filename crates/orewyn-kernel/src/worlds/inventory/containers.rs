//! The containers that plugins read and change by their position.

use orewyn_shared::world::{BlockPos, BlockRegistry, ChunkPos};

use super::writes;
use crate::kernel::inventory::composter_slot;
use crate::kernel::inventory::container::resolve;
use crate::kernel::inventory::transfer::composter::level_of;
use crate::kernel::worlds::{Op, Sender, Worlds};
use crate::model::item::{ItemStack, SlotStacks};
use orewyn_contracts::contracts::Handle;

impl Worlds {
    fn block_state(&self, world: &str, [x, y, z]: [i32; 3]) -> Option<u32> {
        self.blocks_at(world, &[[x, y, z]]).into_iter().next()?
    }

    /// The level of the composter at a position; `None` for another block.
    fn composter(&self, registry: &BlockRegistry, world: &str, pos: [i32; 3]) -> Option<u8> {
        level_of(registry, self.block_state(world, pos)?)
    }

    /// Says whether a plugin claims `compost` of the composter, so that a write of its slot
    /// is not checked by the core's rule.
    pub(crate) fn set_composters_claimed(&self, claimed: bool) {
        if self.composters_claimed() != claimed {
            self.composters.set(claimed);
        }
    }

    pub(crate) fn composters_claimed(&self) -> bool {
        self.composters.read().is_ok_and(|c| **c)
    }

    /// Refuses a write that the block at a position cannot hold, while the plugin can still
    /// keep the items.
    fn check_slots(
        &self,
        world: &str,
        pos: [i32; 3],
        writes: &[(u8, Option<ItemStack>)],
    ) -> Result<(), String> {
        let Ok(registry) = self.registry_or_err() else {
            return Ok(());
        };
        if let Some(level) = self.composter(&registry, world, pos) {
            let slot = writes.iter().find(|w| w.0 == 0);
            if let Some((_, stack)) = slot {
                let claimed = self.composters_claimed();
                composter_slot::asked(&*self.item_data()?, level, stack.as_ref(), claimed)?;
            }
            return Ok(());
        }
        match resolve(&registry, |p| self.block_state(world, p), pos) {
            Some((kind, _)) => kind.check_counts(writes),
            None => Ok(()),
        }
    }

    /// The number of slots of the container at a position, and what they hold.
    ///
    /// # Errors
    ///
    /// A handle that is no world, a chunk that is not loaded, or a block that holds no items.
    pub fn container(&self, world: Handle, pos: [i32; 3]) -> Result<(u8, SlotStacks), String> {
        let (id, _) = self.row_of(world).ok_or("not a live world handle")?;
        let none = || "no container is there, or its chunk is not loaded".to_owned();
        let registry = self.registry_or_err()?;
        if let Some(level) = self.composter(&registry, &id, pos) {
            return Ok(composter_slot::slots(&*self.item_data()?, level));
        }
        let (kind, at) = resolve(&registry, |p| self.block_state(&id, p), pos).ok_or_else(none)?;
        let (_, size) = kind.slots().ok_or_else(none)?;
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

    /// Asks to set slots of a container at the end of the tick; `None` empties it.
    ///
    /// # Errors
    ///
    /// A handle that is no world, a stack that the block cannot hold, or too many changes in
    /// one tick.
    pub fn set_container(
        &self,
        shown: &Self,
        by: &Sender<'_>,
        world: Handle,
        pos: [i32; 3],
        slots: Option<SlotStacks>,
    ) -> Result<(), String> {
        if let (Some(slots), Some((id, _))) = (&slots, self.row_of(world)) {
            shown.check_slots(&id, pos, slots)?;
        }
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
