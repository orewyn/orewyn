//! The enchanting table: vanilla's `EnchantmentMenu` over the enchantment data.

use orewyn_shared::world::enchanting::{BUTTONS, Offer};

use crate::vanilla::loot::data::{LootData, Registry};
use crate::vanilla::loot::function::enchant::select;
use crate::vanilla::loot::item::{ItemStack, id};
use crate::vanilla::loot::random::{LootRandom, pick};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// The most bookshelves that count.
const MOST_BOOKSHELVES: i32 = 15;

/// The three buttons of a table for `item`.
pub(crate) fn offers(data: &LootData, item: &str, seed: i32, bookshelves: i32) -> [Offer; BUTTONS] {
    let mut offers = [Offer::default(); BUTTONS];
    let stack = ItemStack::new(id(item), 1);
    if data.items.enchantability(&stack).is_none() {
        return offers;
    }
    let mut random = LegacyRandom::new(i64::from(seed));
    let shelves = bookshelves.clamp(0, MOST_BOOKSHELVES);
    for (slot, offer) in (0..).zip(offers.iter_mut()) {
        offer.cost = cost(&mut random, slot, shelves);
    }
    for (slot, offer) in offers.iter_mut().enumerate() {
        if offer.cost > 0 {
            let mut random = LegacyRandom::new(0);
            let list = list(data, &mut random, &stack, seed, slot, offer.cost);
            let shown = pick(&mut random, list.len()).and_then(|at| list.get(at));
            offer.clue = shown.and_then(|&(at, level)| Some((i32::try_from(at).ok()?, level)));
        }
    }
    offers
}

/// What the button `button` puts on `item`, by enchantment ID.
pub(crate) fn chosen(
    data: &LootData,
    item: &str,
    seed: i32,
    button: usize,
    cost: i32,
) -> Vec<(String, i32)> {
    let mut random = LegacyRandom::new(0);
    let stack = ItemStack::new(id(item), 1);
    list(data, &mut random, &stack, seed, button, cost)
        .into_iter()
        .filter_map(|(at, level)| Some((data.enchantments.get(at)?.0.to_string(), level)))
        .collect()
}

/// Whether `block` is in the block tag `tag`.
pub(crate) fn tagged(data: &LootData, tag: &str, block: &str) -> bool {
    let members = data.tags.tag(Registry::Block, &id(tag), tag);
    members.is_ok_and(|m| m.iter().any(|name| &**name == block))
}

/// `getEnchantmentCost`: 0 for a button that would cost less than its place.
fn cost(random: &mut LegacyRandom, slot: i32, shelves: i32) -> i32 {
    let base =
        random.next_int_bounded(8) + 1 + (shelves >> 1) + random.next_int_bounded(shelves + 1);
    let cost = match slot {
        0 => (base / 3).max(1),
        1 => base * 2 / 3 + 1,
        _ => base.max(shelves * 2),
    };
    if cost < slot + 1 { 0 } else { cost }
}

/// `getEnchantmentList`, as positions with their levels. It seeds `random`, which the
/// caller draws the clue from afterwards.
fn list(
    data: &LootData,
    random: &mut LegacyRandom,
    stack: &ItemStack,
    seed: i32,
    button: usize,
    cost: i32,
) -> Vec<(usize, i32)> {
    let button = i32::try_from(button).unwrap_or(0);
    *random = LegacyRandom::new(i64::from(seed.wrapping_add(button)));
    let tag = "minecraft:in_enchanting_table";
    let Ok(members) = data.tags.tag(Registry::Enchantment, &id(tag), tag) else {
        return Vec::new();
    };
    let options: Vec<usize> = members
        .iter()
        .filter_map(|name| data.enchantments.index(name))
        .collect();
    let mut list = select(data, random, stack, &options, cost);
    if stack.is("minecraft:book") && list.len() > 1 {
        let dropped = random.int(i32::try_from(list.len()).unwrap_or(1));
        if let Ok(dropped) = usize::try_from(dropped) {
            list.remove(dropped);
        }
    }
    list
}
