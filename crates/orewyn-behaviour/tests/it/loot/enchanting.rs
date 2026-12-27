//! Which blocks around an enchanting table give it power.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;

use orewyn_behaviour::loot::Book;
use orewyn_shared::world::enchanting::EnchantingTable;

fn book() -> Option<Book> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.join("data/minecraft/loot_table").is_dir() {
        eprintln!("data/vanilla/26.4.1 has no loot tables: run `cargo xtask extract-data`");
        return None;
    }
    Some(Book::new(dir))
}

#[test]
fn bookshelves_give_power_through_what_is_replaceable() {
    let Some(book) = book() else { return };
    assert!(book.gives_power("minecraft:bookshelf"));
    assert!(!book.gives_power("minecraft:chiseled_bookshelf"));
    assert!(book.passes_power("minecraft:air"));
    assert!(!book.passes_power("minecraft:stone"));
}
