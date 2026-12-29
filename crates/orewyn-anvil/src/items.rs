//! Item stacks in vanilla's NBT: `id`, `count` and `components`, in the `Items` of a container
//! block entity and in a player file. One that the data does not have is left out, with a
//! warning ([ADR-0176](../../../docs/adr/ADR-0176-items-in-the-vanilla-format.md)).

use super::{block_data, convert::dress_stand, convert::fill_frame};
use crate::model::Reader;
use crate::model::item::{
    ContainerData, ContainerFormat, InstrumentRef, ItemModifier, ItemReach, ItemStack, ItemTable,
    LoadedProjectile, PlacedBlock, PotionContents,
};
use crate::wire::NbtCompound;
pub(crate) use components::decode;
use orewyn_shared::world::behaviour::{ItemEdit, ItemFacts};
pub(crate) use slots::{read_slots, write_slots};
pub(crate) use stack::read_stack;

mod anvil;
mod appearance;
mod beacon;
mod book_text;
mod brewing;
mod comparator;
mod components;
mod cooking;
mod crafter;
mod crossbow;
mod data;
mod entity_data;
use stack::int;
mod display;
mod gateway;
mod held;
mod hive;
mod instrument;
mod jigsaw_block;
mod loot;
mod nested;
mod placed;
mod potion;
mod reach;
mod shoulder;
mod sign;
mod slots;
mod spawner;
mod stack;
mod stored;
mod structure_block;
mod testing;
mod washing;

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
        stack: Option<&ItemStack>,
        by_hand: bool,
    ) -> Option<(Vec<u8>, Vec<u8>)> {
        dress_stand(nbt, slot, stack.map(ItemStack::to_nbt).as_ref(), by_hand)
    }

    fn fill_frame(
        &self,
        nbt: &[u8],
        stack: Option<&ItemStack>,
        turn: u8,
    ) -> Option<(Vec<u8>, Vec<u8>)> {
        fill_frame(nbt, stack.map(ItemStack::to_nbt).as_ref(), turn)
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
        data::read(table, nbt)
    }

    fn write(&self, old: &[u8], block_entity: &str, data: &ContainerData) -> Vec<u8> {
        data::write(old, block_entity, data)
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

    fn resolve_book(&self, components: &[u8], reader: &mut dyn Reader) -> Option<Vec<u8>> {
        book_text::resolve(components, reader)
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

    fn json_components(&self, json: &str) -> Option<NbtCompound> {
        loot::json_components(json)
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

    fn reach(&self, components: &[u8]) -> ItemReach {
        reach::item_reach(components)
    }

    fn attribute_modifiers(&self, components: &[u8]) -> Option<Vec<ItemModifier>> {
        reach::attribute_modifiers(components)
    }

    fn potion(&self, components: &[u8]) -> PotionContents {
        potion::potion(components)
    }

    fn instrument(&self, components: &[u8]) -> Option<InstrumentRef> {
        instrument::instrument(components)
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
