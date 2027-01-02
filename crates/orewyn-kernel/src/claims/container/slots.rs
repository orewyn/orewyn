//! The slots of a container, as a claim call reads and sets them.

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::packed;

use super::Level;
use crate::kernel::inventory::transfer::Place;
use crate::kernel::inventory::transfer::composter::level_at;
use crate::kernel::inventory::{Kind, change_slots, composter_slot};
use crate::model::item::{ContainerData, ItemStack, SlotStacks};

/// The slot of the input of a furnace, and of the ingredient of a brewing stand.
const INPUT: u8 = 0;
const INGREDIENT: u8 = 3;

fn item_in(data: &ContainerData, slot: u8) -> Option<i32> {
    data.items.iter().find(|i| i.0 == slot).map(|i| i.1.kind.id)
}

impl Level {
    /// The number of slots of the container at `at`, and what they hold, both halves of a
    /// large chest together.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or a block that holds no items.
    pub fn container(&mut self, world: Handle, at: u64) -> Result<(u8, SlotStacks), String> {
        self.check(world)?;
        let pos = packed::block_at(at).into();
        if let Some(level) = level_at(&self.chunks, pos) {
            return Ok(composter_slot::slots(&*self.items()?, level));
        }
        let (kind, halves, size) = self.find(at)?;
        let mut slots = SlotStacks::new();
        let mut first = 0_u8;
        for place in halves {
            for (slot, stack) in self.read_part(place, kind)?.items {
                if slot < size {
                    slots.push((first + slot, Some(stack)));
                }
            }
            first = first.saturating_add(size);
        }
        Ok((first, slots))
    }

    /// Sets slots of the container at `at`; a slot that it does not have is left out.
    ///
    /// # Errors
    ///
    /// As for [`Self::container`], a question of a station, or more than 32,768 blocks and
    /// containers in one call.
    pub fn set_container(
        &mut self,
        world: Handle,
        at: u64,
        writes: &[(u8, Option<ItemStack>)],
    ) -> Result<(), String> {
        self.check(world)?;
        if !self.stock.writes {
            return Err("a station's question changes no container".to_owned());
        }
        self.count()?;
        let pos = packed::block_at(at).into();
        if let Some(level) = level_at(&self.chunks, pos) {
            return self.set_composter(pos, level, writes);
        }
        let (kind, halves, size) = self.find(at)?;
        kind.check_counts(writes)?;
        for (half, place) in halves.into_iter().enumerate() {
            let first = half * usize::from(size);
            let changes: Vec<(usize, Option<ItemStack>)> = writes
                .iter()
                .filter_map(|(slot, stack)| {
                    let i = usize::from(*slot).checked_sub(first)?;
                    (i < usize::from(size)).then(|| (i, stack.clone()))
                })
                .collect();
            if changes.is_empty() {
                continue;
            }
            let mut data = self.read_part(place, kind)?;
            let [input, ingredient] = [INPUT, INGREDIENT].map(|s| item_in(&data, s));
            let disc = (kind == Kind::Jukebox).then(|| data.items.clone());
            change_slots(&mut data, &changes);
            if let Place::Block(pos) = place
                && disc.is_some_and(|old| old != data.items)
            {
                self.stock.discs.insert(pos);
            }
            // Another input cooks from the beginning, and another ingredient brews anew.
            if matches!(kind, Kind::Furnace(_)) && item_in(&data, INPUT) != input {
                (data.furnace.cooked, data.furnace.cook_total) = (0, 0);
            }
            if kind == Kind::Brewing && item_in(&data, INGREDIENT) != ingredient {
                (data.brewing.brew_time, data.brewing.total_brew_time) = (0, 0);
            }
            self.write_part(place, kind, &data)?;
        }
        Ok(())
    }
}
