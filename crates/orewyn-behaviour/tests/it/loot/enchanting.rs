//! Which blocks around an enchanting table give it power.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::loot::common::book;
use orewyn_shared::world::enchanting::EnchantingTable;

#[test]
fn bookshelves_give_power_through_what_is_replaceable() {
    let Some(book) = book() else { return };
    assert!(book.gives_power("minecraft:bookshelf"));
    assert!(!book.gives_power("minecraft:chiseled_bookshelf"));
    assert!(book.passes_power("minecraft:air"));
    assert!(!book.passes_power("minecraft:stone"));
}
