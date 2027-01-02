//! The containers of the blocks that a claim call reads and writes. A write is in the block
//! entity at once, so later reads and writes of the same call see it, and comparators hear of
//! it in the order of the other writes.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::packed;

use super::level::Level;
use super::table::Start;
use crate::kernel::blocks::write::Editor;
use crate::kernel::inventory::transfer::Place;
use crate::kernel::inventory::{Active, Emptied, Kind, Stand};
use crate::model::item::{ContainerData, ItemData};
use orewyn_contracts::BlockHook;

/// The kind of a container, where its slots are and the slots of each part.
type Found = (Kind, Vec<Place>, u8);

mod slots;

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

    /// The container of the block at `at`, or else a minecart or chest boat that reaches
    /// into it, which is where the core's hoppers move items.
    fn find(&self, at: u64) -> Result<Found, String> {
        let pos = packed::block_at(at).into();
        let block = self.chunks.container(pos).and_then(|(kind, at)| {
            let at = at.into_iter().map(Place::Block).collect();
            Some((kind, at, kind.slots()?.1))
        });
        let vehicle = || {
            let (held, kind) = self.chunks.vehicle_container(pos, None)?;
            Some((kind, vec![Place::Vehicle(held)], kind.entity()?.1))
        };
        block
            .or_else(vehicle)
            .ok_or_else(|| "no container is there, or its chunk is not loaded".to_owned())
    }

    /// What one part of a container holds now.
    fn read_part(&mut self, place: Place, kind: Kind) -> Result<ContainerData, String> {
        match place {
            Place::Block(pos) => self.contents(pos, kind),
            Place::Vehicle(held) => {
                // As for the loot of a block: its plugin is asked right after the call.
                if self.stock.writes {
                    self.stock.vehicles_read.push(held);
                }
                Ok(self.chunks.vehicle_contents(held, &*self.items()?))
            }
        }
    }

    fn write_part(&mut self, place: Place, kind: Kind, data: &ContainerData) -> Result<(), String> {
        match place {
            Place::Block(pos) => self.store(pos, kind, data),
            Place::Vehicle(held) => {
                let items = self.items()?;
                self.chunks.set_vehicle_contents(held, &items, data);
                self.stock.vehicles_written.push(held);
                Ok(())
            }
        }
    }

    /// What one block of a container holds now.
    fn contents(&mut self, pos: Pos, kind: Kind) -> Result<ContainerData, String> {
        let items = self.items()?;
        let format = items
            .format
            .as_ref()
            .ok_or("this instance keeps no block entities")?;
        // The plugin that claims the loot of this container cannot be called while another
        // call runs, so it is asked right after it.
        if let Some(owner) = self.loot_claim(pos) {
            let has_loot = self
                .chunks
                .block_entity(pos)
                .and_then(|n| format.take_loot(n));
            // Rolling loot writes the container.
            if self.stock.writes && has_loot.is_some() {
                self.wait_for_loot(owner, pos);
            }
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
            at: packed::block(pos.into()),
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
        let found = chunks.container(pos);
        let (Some((kind, _)), Some(state)) = (found, chunks.state(pos)) else {
            return Ok(());
        };
        if kind.entity().is_none() {
            return Ok(());
        }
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
            self.contents(pos, kind)?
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
}
