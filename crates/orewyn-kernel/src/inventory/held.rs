//! Containers as items: a shulker box keeps its contents when broken, and every container
//! takes the contents of the item that places it.

use crate::model::item::{ItemStack, PlacedBlock};
use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::container::Kind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// What a broken container held drops where it stood. A shulker box drops as one item with
    /// its contents, as in vanilla: always in survival, and in creative only if it has
    /// something to keep. A furnace also drops the experience that it owes.
    pub(crate) fn empty_container(&mut self, world: &str, pos: Pos, creative: bool) {
        let Some((kind, _)) = self.container_at(world, pos) else {
            return;
        };
        if kind == Kind::Shulker {
            if let Some(item) = self.boxed(world, pos, creative) {
                self.made_flow(&item, crate::kernel::item_flow::Cause::Mined);
                self.drop_from_block(world, pos, item);
            }
        } else if kind == Kind::Pot {
            self.empty_pot(world, pos, creative);
        } else if kind.entity().is_some() {
            // A chest that nobody opened still has only the name of its loot table.
            self.unpack_loot(world, pos, kind, None);
            let data = self.read_container(world, pos);
            for (_, stack) in data.items {
                self.drop_from_block(world, pos, stack);
            }
            if matches!(kind, Kind::Furnace(_)) {
                let points = self.owed_points(pos, data.recipes_used);
                self.drop_experience(world, pos, points);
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

    /// Gives the block entity of a just placed block what the item's components keep.
    pub(crate) fn fill_placed(&mut self, player: EntityId, pos: Pos, state: u32, item: &ItemStack) {
        if item.components.is_empty() {
            return;
        }
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        let Some(block_entity) = self.block_entity_of(&world, state) else {
            return;
        };
        let slots = match self.container_at(&world, pos).and_then(|(k, _)| k.entity()) {
            Some((_, slots)) => slots,
            None => 0,
        };
        let block = PlacedBlock {
            block_entity: &block_entity,
            slots,
            data: self.may_set_data(player, &block_entity),
        };
        let data = &self.inventories.data;
        let (Some(format), Some(chunks)) = (&data.format, self.chunks.get_mut(&world)) else {
            return;
        };
        let old = chunks.block_entity(pos).unwrap_or_default().to_vec();
        if let Some(nbt) = format.filled_by_item(&data.table, &old, &block, &item.components) {
            chunks.set_block_entity(pos, nbt);
            self.block_entity_written(&world, pos);
        }
    }

    fn block_entity_of(&self, world: &str, state: u32) -> Option<String> {
        let block = self.chunks.get(world)?.registry()?.block_name(state)?;
        self.commands.block_entities.get(block).cloned()
    }

    /// The state with the properties that the item keeps, such as a hive's honey level.
    pub(crate) fn with_kept_state(&self, player: EntityId, state: u32, item: &ItemStack) -> u32 {
        let kept = self.inventories.data.format.as_ref();
        let kept = kept.map(|f| f.kept_state(&item.components));
        let world = self.members.get(&player);
        let registry = world.and_then(|w| self.chunks.get(w)?.registry());
        let Some(registry) = registry else {
            return state;
        };
        // One by one, so that a value that the block does not have changes nothing else.
        kept.into_iter()
            .flatten()
            .fold(state, |state, (key, value)| {
                let (Some(name), Some(info)) = (registry.block_name(state), registry.state(state))
                else {
                    return state;
                };
                let properties: Vec<(&str, &str)> = info
                    .pairs()
                    .map(|(k, v)| (k, if k == key { value.as_str() } else { v }))
                    .collect();
                registry.state_id(name, &properties).unwrap_or(state)
            })
    }
}
