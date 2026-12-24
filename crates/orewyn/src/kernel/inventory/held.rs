//! Containers as items: a shulker box keeps its contents when broken, and every container
//! takes the contents of the item that places it.

use crate::model::item::ItemStack;
use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::container::Kind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// What a broken container held goes to the player: there are no items on the ground yet.
    /// A shulker box goes as one item with its contents, as vanilla drops it: always in
    /// survival, and in creative only if it has something to keep.
    pub(crate) fn empty_container(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
        creative: bool,
    ) -> Result<(), String> {
        let Some((kind, _)) = self.container_at(world, pos) else {
            return Ok(());
        };
        if kind == Kind::Shulker {
            return self.take_box(player, world, pos, creative);
        }
        if kind.entity().is_some() {
            for (_, stack) in self.read_container(world, pos).items {
                self.store_or_delete(player, stack);
            }
            self.show_window(player);
        }
        Ok(())
    }

    fn take_box(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
        creative: bool,
    ) -> Result<(), String> {
        let data = &self.inventories.data;
        let Some(format) = &data.format else {
            return Ok(());
        };
        let Some(chunks) = self.chunks.get(world) else {
            return Ok(());
        };
        let components = chunks
            .block_entity(pos)
            .map(|nbt| format.to_item(&data.table, nbt))
            .unwrap_or_default();
        let kind = chunks
            .state(pos)
            .and_then(|s| chunks.registry()?.block_name(s))
            .and_then(|name| data.table.get(name));
        let Some(mut item) = kind.and_then(|k| ItemStack::new(k, 1)) else {
            return Ok(());
        };
        if creative && components.is_empty() {
            return Ok(());
        }
        item.components = components.into();
        // The box stays where it is rather than lose what it holds.
        if self.store(player, item).is_some() {
            return Err("the inventory is full".to_owned());
        }
        self.show_window(player);
        Ok(())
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
