//! Filling a container from its loot table, the first time that a player opens it.

use crate::kernel::item_flow::Cause;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::loot::{ContainerLoot, LootBook};

use orewyn_contracts::Part;

use super::container::Kind;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::tick::State;
use crate::model::item::{ContainerData, ContainerFormat, ItemTable};

impl State {
    /// A block entity with a `LootTable` gets its items and loses the table. On an error it keeps
    /// the table, so nothing is lost.
    pub(super) fn unpack_loot(&mut self, world: &str, pos: Pos, kind: Kind) -> Option<String> {
        let (_, size) = kind.entity()?;
        // The table stays on the block, so that the loot is there when the part is on again.
        if !self.cfg.parts.on(Part::Loot) {
            return None;
        }
        let (Some(format), Some(book), Some(chunks)) = (
            self.inventories.data.format.clone(),
            self.worlds.loot_book(),
            self.chunks.get_mut(world),
        ) else {
            return None;
        };
        let items = &self.inventories.data.table;
        let (table, data) = unpack_loot(chunks, &*format, &*book, items, (world, pos, size))?;
        self.write_container(world, pos, kind, &data);
        self.block_flow(world, pos, None, Cause::Loot);
        Some(table)
    }
}

/// Rolls the loot of the container at `pos` of `size` slots and takes the table off its block
/// entity. Gives the table and the contents, which the caller writes.
pub(crate) fn unpack_loot(
    chunks: &mut WorldChunks,
    format: &dyn ContainerFormat,
    book: &dyn LootBook,
    items: &ItemTable,
    (world, pos, size): (&str, Pos, u8),
) -> Option<(String, ContainerData)> {
    let (table, seed, rest) = chunks.block_entity(pos).and_then(|n| format.take_loot(n))?;
    let mut data = format.read(items, &rest);
    let loot = ContainerLoot {
        world,
        world_seed: chunks.seed(),
        table: &table,
        seed,
    };
    fill(book, format, items, loot, size, &mut data)?;
    chunks.set_block_entity(pos, rest);
    Some((table, data))
}

/// Adds the loot to the free slots of `data`. `None` if the table could not be rolled.
pub(super) fn fill(
    book: &dyn LootBook,
    format: &dyn ContainerFormat,
    items: &ItemTable,
    loot: ContainerLoot<'_>,
    size: u8,
    data: &mut ContainerData,
) -> Option<()> {
    let free = (0..usize::from(size))
        .filter(|slot| data.items.iter().all(|(at, _)| usize::from(*at) != *slot))
        .collect();
    let table = loot.table.to_owned();
    let filled = match book.fill(loot, free) {
        Ok(filled) => filled,
        Err(why) => {
            tracing::warn!(
                minecraft.loot_table.id = %table,
                exception.message = %why,
                "a container has no loot"
            );
            return None;
        }
    };
    data.items.extend(filled.into_iter().filter_map(|(at, s)| {
        let stack = format.loot_stack(items, &s.item, s.count, &s.components)?;
        Some((u8::try_from(at).ok()?, stack))
    }));
    Some(())
}
