//! The containers of the blocks that a claim call reads and writes. A write is in the block
//! entity at once, so later reads and writes of the same call see it, and comparators hear of
//! it in the order of the other writes.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::packed;

use super::level::Level;
use super::table::Start;
use crate::kernel::blocks::write::Editor;
use crate::kernel::inventory::transfer::composter::level_at;
use crate::kernel::inventory::{
    Active, Emptied, Kind, Stand, change_slots, composter_slot, resolve, unpack_loot,
};
use crate::model::item::{ContainerData, ItemData, ItemStack, SlotStacks};
use orewyn_contracts::BlockHook;
use orewyn_contracts::contracts::Handle;

/// The slot of the input of a furnace, and of the ingredient of a brewing stand.
const INPUT: u8 = 0;
const INGREDIENT: u8 = 3;

/// The kind of a container, its blocks and the slots of each.
type Found = (Kind, Vec<Pos>, u8);

fn item_in(data: &ContainerData, slot: u8) -> Option<i32> {
    data.items.iter().find(|i| i.0 == slot).map(|i| i.1.kind.id)
}

impl Level {
    /// What the instance knows about items.
    ///
    /// # Errors
    ///
    /// An instance with no items.
    pub fn items(&self) -> Result<Arc<ItemData>, String> {
        let items = self.chunks.live.items.clone();
        items.ok_or_else(|| "this instance has no items".to_owned())
    }

    fn find(&self, at: u64) -> Result<Found, String> {
        let pos = packed::block_at(at);
        let chunks = &self.chunks;
        chunks
            .registry()
            .and_then(|r| resolve(r, |p| chunks.state(p), pos))
            .and_then(|(kind, at)| Some((kind, at, kind.slots()?.1)))
            .ok_or_else(|| "no container is there, or its chunk is not loaded".to_owned())
    }

    /// What one block of a container holds now, after it got its loot.
    fn contents(&mut self, pos: Pos, kind: Kind, size: u8) -> Result<ContainerData, String> {
        let items = self.items()?;
        let format = items
            .format
            .as_ref()
            .ok_or("this instance keeps no block entities")?;
        // The plugin that claims the loot of this container cannot be called while another
        // call runs, so it is asked right after it.
        let claimed = self.loot_claim(pos);
        let stock = &mut self.stock;
        // Rolling loot writes the container.
        if let Some(owner) = claimed {
            let has_loot = self
                .chunks
                .block_entity(pos)
                .and_then(|n| format.take_loot(n));
            if stock.writes && has_loot.is_some() {
                self.wait_for_loot(owner, pos);
            }
        } else if stock.writes
            && let Some(book) = &stock.loot
            && let Some(unpacked) = unpack_loot(
                &mut self.chunks,
                &**format,
                &**book,
                &items.table,
                (&stock.world, pos, size),
                (None, None),
            )
        {
            self.store(pos, kind, &unpacked.1)?;
        }
        // An active furnace or stand holds its timers, which its block entity has late. One
        // that another block replaced in this call is of no use.
        let (world, stock) = (&self.stock.world, &self.stock);
        let active = self.chunks.block_entity(pos).and_then(|_| match kind {
            Kind::Furnace(_) => stock.furnaces.get(world, pos).map(Active::data),
            Kind::Brewing => stock.stands.get(world, pos).map(Stand::data),
            Kind::Campfire => stock.campfires.get(&(world.clone(), pos)).cloned(),
            _ => None,
        });
        Ok(active.unwrap_or_else(|| {
            let nbt = self.chunks.block_entity(pos);
            nbt.map_or_else(ContainerData::default, |n| format.read(&items.table, n))
        }))
    }

    fn loot_claim(&self, pos: Pos) -> Option<u16> {
        let state = BlockView::state(&self.chunks, pos)?;
        self.chunks.ticks.claimed.owner(state, BlockHook::Loot)
    }

    fn wait_for_loot(&mut self, owner: u16, pos: Pos) {
        self.chunks.ticks.claimed.starts.push(Start {
            owner,
            hook: BlockHook::Loot,
            at: packed::block(pos),
            data: None,
        });
    }

    /// Takes what the container at `pos` holds before its block is destroyed. It drops at the
    /// end of the tick, as the loot of the block does.
    ///
    /// # Errors
    ///
    /// A question of a station, or a container that cannot be read.
    pub(super) fn take_out(&mut self, pos: Pos) -> Result<(), String> {
        let chunks = &self.chunks;
        let found = chunks
            .registry()
            .and_then(|r| resolve(r, |p| chunks.state(p), pos));
        let (Some((kind, _)), Some(state)) = (found, chunks.state(pos)) else {
            return Ok(());
        };
        let Some((_, size)) = kind.entity() else {
            return Ok(());
        };
        if self.items().map_or(true, |i| i.format.is_none()) {
            return Ok(());
        }
        if !self.stock.writes {
            return Err("a station's question destroys no container".to_owned());
        }
        // A shulker box keeps its loot table in the item that it drops as.
        let data = if matches!(kind, Kind::Shulker | Kind::Pot) {
            let nbt = self.chunks.block_entity(pos);
            let items = self.items()?;
            let read = |n| items.format.as_ref().map(|f| f.read(&items.table, n));
            nbt.and_then(read).unwrap_or_default()
        } else {
            self.contents(pos, kind, size)?
        };
        let nbt = self.chunks.block_entity(pos).map(<[u8]>::to_vec);
        // A container that is put here in the same call starts anew.
        self.stock.furnaces.forget(&self.stock.world, pos);
        self.stock.stands.forget(&self.stock.world, pos);
        self.stock
            .campfires
            .remove(&(self.stock.world.clone(), pos));
        let emptied = Emptied {
            kind,
            state,
            nbt,
            data,
        };
        self.changed.emptied.push((pos, emptied));
        Ok(())
    }

    fn store(&mut self, pos: Pos, kind: Kind, data: &ContainerData) -> Result<(), String> {
        let items = self.items()?;
        let (Some(format), Some((entity, _))) = (&items.format, kind.entity()) else {
            return Err("this instance keeps no block entities".to_owned());
        };
        let old = self.chunks.block_entity(pos).unwrap_or_default();
        let nbt = format.write(old, entity, data);
        self.chunks.set_block_entity(pos, nbt);
        self.stock.furnaces.forget(&self.stock.world, pos);
        self.stock.stands.forget(&self.stock.world, pos);
        self.stock
            .campfires
            .remove(&(self.stock.world.clone(), pos));
        self.stock.written.insert(pos);
        let mut editor = Editor::new(&mut self.chunks, &mut self.changed);
        if kind == Kind::Bookshelf {
            editor.show_books(pos, data);
        }
        editor.tell_comparators(pos);
        Ok(())
    }

    /// The number of slots of the container at `at`, and what they hold, both halves of a
    /// large chest together.
    ///
    /// # Errors
    ///
    /// Another world than the call's, or a block that holds no items.
    pub fn container(&mut self, world: Handle, at: u64) -> Result<(u8, SlotStacks), String> {
        self.check(world)?;
        let pos = packed::block_at(at);
        if let Some(level) = level_at(&self.chunks, pos) {
            return Ok(composter_slot::slots(&*self.items()?, level));
        }
        let (kind, halves, size) = self.find(at)?;
        let mut slots = SlotStacks::new();
        let mut first = 0_u8;
        for pos in halves {
            for (slot, stack) in self.contents(pos, kind, size)?.items {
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
        let pos = packed::block_at(at);
        if let Some(level) = level_at(&self.chunks, pos) {
            return self.set_composter(pos, level, writes);
        }
        let (kind, halves, size) = self.find(at)?;
        kind.check_counts(writes)?;
        for (half, pos) in halves.into_iter().enumerate() {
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
            let mut data = self.contents(pos, kind, size)?;
            let [input, ingredient] = [INPUT, INGREDIENT].map(|s| item_in(&data, s));
            let disc = (kind == Kind::Jukebox).then(|| data.items.clone());
            change_slots(&mut data, &changes);
            if disc.is_some_and(|old| old != data.items) {
                self.stock.discs.insert(pos);
            }
            // Another input cooks from the beginning, and another ingredient brews anew.
            if matches!(kind, Kind::Furnace(_)) && item_in(&data, INPUT) != input {
                (data.furnace.cooked, data.furnace.cook_total) = (0, 0);
            }
            if kind == Kind::Brewing && item_in(&data, INGREDIENT) != ingredient {
                (data.brewing.brew_time, data.brewing.total_brew_time) = (0, 0);
            }
            self.store(pos, kind, &data)?;
        }
        Ok(())
    }
}
