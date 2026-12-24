//! Containers as items: a shulker box keeps its contents when broken, and every container
//! takes the contents of the item that places it.

use crate::model::item::ItemStack;
use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::container::Kind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// What a broken container held drops where it stood. A shulker box drops as one item with
    /// its contents, as in vanilla: always in survival, and in creative only if it has
    /// something to keep.
    pub(crate) fn empty_container(&mut self, world: &str, pos: Pos, creative: bool) {
        let Some((kind, _)) = self.container_at(world, pos) else {
            return;
        };
        if kind == Kind::Shulker {
            if let Some(item) = self.boxed(world, pos, creative) {
                self.drop_from_block(world, pos, item);
            }
        } else if kind.entity().is_some() {
            // A chest that nobody opened still has only the name of its loot table.
            self.unpack_loot(world, pos, kind);
            for (_, stack) in self.read_container(world, pos).items {
                self.drop_from_block(world, pos, stack);
            }
        }
    }

    /// The shulker box at `pos` as an item, with what it holds.
    fn boxed(&self, world: &str, pos: Pos, creative: bool) -> Option<ItemStack> {
        let data = &self.inventories.data;
        let format = data.format.as_ref()?;
        let chunks = self.chunks.get(world)?;
        let components = chunks
            .block_entity(pos)
            .map(|nbt| format.to_item(&data.table, nbt))
            .unwrap_or_default();
        let name = chunks.registry()?.block_name(chunks.state(pos)?)?;
        let mut item = ItemStack::new(data.table.get(name)?, 1)?;
        if creative && components.is_empty() {
            return None;
        }
        item.components = components.into();
        Some(item)
    }

    /// Fills the block entities of just placed containers from the item's components.
    pub(crate) fn fill_placed(
        &mut self,
        player: EntityId,
        placed: &[(Pos, u32)],
        item: &ItemStack,
    ) {
        if item.components.is_empty() {
            return;
        }
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        for (pos, _) in placed {
            let entity = self
                .container_at(&world, *pos)
                .and_then(|(kind, _)| kind.entity());
            let Some((entity, size)) = entity else {
                continue;
            };
            let data = &self.inventories.data;
            let (Some(format), Some(chunks)) = (&data.format, self.chunks.get_mut(&world)) else {
                continue;
            };
            let old = chunks.block_entity(*pos).unwrap_or_default().to_vec();
            if let Some(nbt) =
                format.filled_by_item(&data.table, &old, entity, size, &item.components)
            {
                chunks.set_block_entity(*pos, nbt);
                self.tell_comparators(&world, *pos);
            }
        }
    }
}
