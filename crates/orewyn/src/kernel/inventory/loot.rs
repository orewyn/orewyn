//! Filling a container from its loot table, the first time that a player opens it.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::loot::ContainerLoot;

use super::container::Kind;
use crate::kernel::tick::State;

impl State {
    /// `RandomizableContainer.unpackLootTable`: a block entity with a `LootTable` gets its
    /// items and loses the table. On an error it keeps the table, so nothing is lost.
    pub(super) fn unpack_loot(&mut self, world: &str, pos: Pos, kind: Kind) -> Option<String> {
        let (_, size) = kind.entity()?;
        let (Some(format), Some(book), Some(chunks)) = (
            self.inventories.data.format.clone(),
            self.worlds.loot_book(),
            self.chunks.get_mut(world),
        ) else {
            return None;
        };
        let world_seed = chunks.seed();
        let (table, seed, rest) = chunks.block_entity(pos).and_then(|n| format.take_loot(n))?;
        let items = &self.inventories.data.table;
        let mut data = format.read(items, &rest);
        let free = (0..usize::from(size))
            .filter(|slot| data.items.iter().all(|(at, _)| usize::from(*at) != *slot))
            .collect();
        let loot = ContainerLoot {
            world,
            world_seed,
            table: &table,
            seed,
        };
        let filled = match book.fill(loot, free) {
            Ok(filled) => filled,
            Err(why) => {
                tracing::warn!(%table, "a container has no loot: {why}");
                return None;
            }
        };
        data.items.extend(filled.into_iter().filter_map(|(at, s)| {
            let stack = format.loot_stack(items, &s.item, s.count, &s.components)?;
            Some((u8::try_from(at).ok()?, stack))
        }));
        chunks.set_block_entity(pos, rest);
        self.write_container(world, pos, kind, &data);
        Some(table)
    }
}
