//! Containers as items: a shulker box keeps its contents when broken, and every container
//! takes the contents of the item that places it.

use crate::model::item::{ContainerData, ItemStack, PlacedBlock};
use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::container::Kind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// A container as it was when its block went.
#[derive(Debug)]
pub(crate) struct Emptied {
    pub(crate) kind: Kind,
    /// The block state that the container had.
    pub(crate) state: u32,
    /// Its block entity.
    pub(crate) nbt: Option<Vec<u8>>,
    /// What it held, which an active furnace or stand has ahead of its block entity.
    pub(crate) data: ContainerData,
}

impl State {
    /// Drops what the container at `pos` holds, before its block goes.
    pub(crate) fn empty_container(&mut self, world: &str, pos: Pos, creative: bool) {
        let Some((kind, _)) = self.container_at(world, pos) else {
            return;
        };
        if kind.entity().is_none() {
            return;
        }
        // A chest that nobody opened still has only the name of its loot table.
        if !matches!(kind, Kind::Shulker | Kind::Pot) {
            self.unpack_loot(world, pos, kind, None);
        }
        let data = self.read_container(world, pos);
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let Some(state) = chunks.state(pos) else {
            return;
        };
        let nbt = chunks.block_entity(pos).map(<[u8]>::to_vec);
        let emptied = Emptied {
            kind,
            state,
            nbt,
            data,
        };
        self.spill_container(world, pos, emptied, creative);
    }

    /// What a broken container held drops where it stood. A shulker box drops as one item with
    /// its contents, as in vanilla: always in survival, and in creative only if it has
    /// something to keep. A furnace also drops the experience that it owes.
    pub(crate) fn spill_container(
        &mut self,
        world: &str,
        pos: Pos,
        emptied: Emptied,
        creative: bool,
    ) {
        match emptied.kind {
            Kind::Shulker => {
                if let Some(item) = self.boxed(world, &emptied, creative) {
                    self.made_flow(&item, crate::kernel::item_flow::Cause::Mined);
                    self.drop_from_block(world, pos, item);
                }
            }
            Kind::Pot => self.empty_pot(world, pos, emptied, creative),
            kind => {
                for (_, stack) in emptied.data.items {
                    self.drop_from_block(world, pos, stack);
                }
                if matches!(kind, Kind::Furnace(_)) {
                    let points = self.owed_points(pos, emptied.data.recipes_used);
                    self.drop_experience(world, pos, points);
                }
            }
        }
    }

    /// A broken shulker box as an item, with what it holds.
    fn boxed(&self, world: &str, emptied: &Emptied, creative: bool) -> Option<ItemStack> {
        let data = &self.inventories.data;
        let format = data.format.as_ref()?;
        let components = emptied
            .nbt
            .as_deref()
            .map(|nbt| format.to_item(&data.table, nbt))
            .unwrap_or_default();
        let registry = self.chunks.get(world)?.registry()?;
        let name = registry.block_name(emptied.state)?;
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
