//! Item stacks in vanilla's NBT: `id`, `count` and `components`, in the `Items` of a container
//! block entity and in a player file. One that the data does not have is left out, with a
//! warning ([ADR 0247](../../../docs/adr/0247-items-in-the-vanilla-format.md)).

use super::{block_data, convert::dress_stand};
use crate::model::item::{
    ContainerData, ContainerFormat, FurnaceTimes, ItemStack, ItemTable, LoadedProjectile,
    PlacedBlock, PotionContents,
};
use crate::wire::{Encode, Nbt, NbtCompound};
use orewyn_shared::world::behaviour::{ItemEdit, ItemFacts};

pub(crate) use components::decode;
pub(crate) use slots::{read_slots, write_slots};
use stack::int;
pub(crate) use stack::read_stack;

mod anvil;
mod appearance;
mod beacon;
mod brewing;
mod comparator;
mod components;
mod cooking;
mod crafter;
mod crossbow;
mod display;
mod held;
mod hive;
mod jigsaw_block;
mod loot;
mod nested;
mod placed;
mod potion;
mod sign;
mod slots;
mod spawner;
mod stack;
mod stored;
mod structure_block;
mod testing;
mod washing;

use cooking::{TIMERS, read_campfire, read_used, write_cooking};
use crafter::{DISABLED, read_disabled, write_disabled};
/// The vanilla format of container block entities.
#[derive(Debug, Clone, Copy, Default)]
pub struct VanillaContainers;

impl ContainerFormat for VanillaContainers {
    fn read_stack(&self, table: &ItemTable, mut nbt: &[u8]) -> Option<ItemStack> {
        read_stack(table, &NbtCompound::decode_stored(&mut nbt).ok()?)
    }

    fn contents(&self, table: &ItemTable, components: &[u8]) -> Option<(Vec<u8>, Vec<ItemStack>)> {
        nested::contents(table, components)
    }

    fn dress_stand(
        &self,
        nbt: &[u8],
        slot: usize,
        stack: &ItemStack,
    ) -> Option<(Vec<u8>, Vec<u8>)> {
        dress_stand(nbt, slot, &stack.to_nbt())
    }

    fn check(&self, nbt: &[u8]) -> Result<Vec<u8>, String> {
        stored::check(nbt)
    }

    fn loaded(&self, components: &[u8]) -> Option<LoadedProjectile> {
        crossbow::loaded(components)
    }

    fn load(&self, components: &[u8], projectile: Option<&LoadedProjectile>) -> Vec<u8> {
        crossbow::load(components, projectile)
    }

    fn check_components(&self, bytes: &[u8]) -> Result<(), String> {
        components::check(bytes)
    }

    fn data_from_text(&self, text: &str) -> Result<Vec<u8>, String> {
        block_data::from_text(text)
    }

    fn with_data(&self, block_entity: &str, data: &[u8]) -> Vec<u8> {
        block_data::block_entity(block_entity, data)
    }

    fn holds_data(&self, block_entity: &[u8], data: &[u8]) -> bool {
        block_data::matches(block_entity, data)
    }

    fn read(&self, table: &ItemTable, nbt: &[u8]) -> ContainerData {
        let c = decode(nbt);
        let [lit, lit_total, cooked, cook_total] =
            TIMERS.map(|k| u16::try_from(int(c.get(k)).unwrap_or(0)).unwrap_or(0));
        ContainerData {
            items: display::read_items(table, &c),
            furnace: FurnaceTimes {
                lit,
                lit_total,
                cooked,
                cook_total,
            },
            brewing: brewing::read(&c),
            recipes_used: read_used(&c),
            campfire: read_campfire(&c),
            disabled: read_disabled(c.get(DISABLED)),
            beacon: beacon::read(&c),
            song_ticks: display::read_song_ticks(&c),
            page: display::read_page(&c),
        }
    }

    fn write(&self, old: &[u8], block_entity: &str, data: &ContainerData) -> Vec<u8> {
        let mut c = decode(old);
        c.insert("id", Nbt::String(block_entity.to_owned()));
        // A beacon keeps no stacks: vanilla writes no list for it.
        if block_entity == beacon::ID {
            beacon::write(&mut c, data.beacon.unwrap_or_default());
        } else if block_entity != "minecraft:conduit" {
            display::write_items(&mut c, block_entity, data);
        }
        write_cooking(&mut c, block_entity, data);
        brewing::write(&mut c, block_entity, data);
        write_disabled(&mut c, block_entity, data.disabled);
        display::write_song_ticks(&mut c, block_entity, data.song_ticks);
        display::write_page(&mut c, block_entity, data);
        let mut out = Vec::new();
        c.encode(&mut out);
        out
    }

    fn edit_book(
        &self,
        table: &ItemTable,
        book: &ItemStack,
        pages: &[String],
        signed: Option<(&str, &str)>,
    ) -> Option<ItemStack> {
        held::edit_book(table, book, pages, signed)
    }

    fn pages(&self, components: &[u8]) -> usize {
        held::pages(components)
    }

    fn last_slot(&self, nbt: &[u8]) -> u8 {
        display::last_slot(&decode(nbt))
    }

    fn sherds(&self, nbt: &[u8]) -> Vec<String> {
        display::sherds(&decode(nbt))
    }

    fn comparator_output(&self, nbt: &[u8]) -> u8 {
        comparator::output(&decode(nbt))
    }

    fn with_comparator_output(&self, old: &[u8], output: u8) -> Vec<u8> {
        comparator::with_output(decode(old), output)
    }

    fn take_loot(&self, nbt: &[u8]) -> Option<(String, i64, Vec<u8>)> {
        loot::take(decode(nbt))
    }

    fn loot_stack(
        &self,
        table: &ItemTable,
        item: &str,
        count: i32,
        components: &str,
    ) -> Option<ItemStack> {
        loot::stack(table, item, count, components)
    }

    fn components_json(&self, stack: &ItemStack) -> String {
        loot::components_json(stack)
    }

    fn to_item(&self, table: &ItemTable, nbt: &[u8]) -> Vec<u8> {
        held::to_item(table, nbt)
    }

    fn picked(&self, table: &ItemTable, nbt: &[u8], keeps: &[(&str, &str)], data: bool) -> Vec<u8> {
        held::picked(table, nbt, keeps, data)
    }

    fn enchant(
        &self,
        table: &ItemTable,
        stack: &ItemStack,
        levels: &[(String, i32)],
    ) -> Option<ItemStack> {
        held::enchant(table, stack, levels)
    }

    fn fireworks(&self, components: &[u8]) -> (u8, usize) {
        crossbow::fireworks(components)
    }

    fn enchantments(&self, components: &[u8]) -> Vec<(String, i32)> {
        held::enchantments(components)
    }

    fn potion(&self, components: &[u8]) -> PotionContents {
        potion::potion(components)
    }

    fn mapped(&self, components: &[u8]) -> bool {
        held::mapped(components)
    }

    fn lodestone(&self, components: &[u8]) -> Option<(String, [i32; 3])> {
        washing::lodestone(components)
    }

    fn enchanted(&self, components: &[u8]) -> bool {
        held::enchanted(components)
    }

    fn filled_by_item(
        &self,
        table: &ItemTable,
        old: &[u8],
        block: &PlacedBlock<'_>,
        components: &[u8],
    ) -> Option<Vec<u8>> {
        placed::from_item(table, old, block, components)
    }

    fn facts(&self, components: &[u8]) -> ItemFacts {
        washing::facts(components)
    }

    fn edited(&self, components: &[u8], edit: &ItemEdit) -> Vec<u8> {
        washing::edited(components, edit)
    }

    fn kept_state(&self, components: &[u8]) -> Vec<(String, String)> {
        placed::kept_state(components)
    }
}

#[cfg(test)]
mod tests;
