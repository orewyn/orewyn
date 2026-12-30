//! What loot keeps of the items: their default components take little memory (#2687).
//!
//! One test only: the counting allocator counts every thread.

use std::alloc::System;
use std::path::Path;

use orewyn_behaviour::loot::Items;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

#[test]
fn the_items_of_loot_take_at_most_a_megabyte() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.join("reports/items").is_dir() {
        eprintln!("data/vanilla/26.4.1 has no item reports: run `cargo xtask extract-data`");
        return;
    }
    let region = Region::new(ALLOC);
    let items = Items::load(&dir).unwrap();
    let change = region.change();
    // A reallocation is in these two already, as what it grew or shrank.
    let held = change.bytes_allocated - change.bytes_deallocated;
    println!("{held} bytes for the items");
    drop(items);
    assert!(held <= 1_000_000, "{held} bytes for the items of loot");
}
