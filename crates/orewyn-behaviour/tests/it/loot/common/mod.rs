//! The vanilla tables for the tests; `cargo xtask extract-data` writes them.

#![allow(
    clippy::expect_used,
    reason = "a test helper fails loudly when the vanilla data is broken"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use orewyn_behaviour::loot::{Book, LootContext, LootTables};
use orewyn_behaviour::worldgen::random::LegacyRandom;

/// The vanilla data, or `None` with a message when it is not extracted.
fn data() -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.join("data/minecraft/loot_table").is_dir() {
        eprintln!("data/vanilla/26.4.1 has no loot tables: run `cargo xtask extract-data`");
        return None;
    }
    Some(dir)
}

pub(crate) fn book() -> Option<Book> {
    data().map(Book::new)
}

/// The tables, or `None` with a message when the data is not extracted.
pub(crate) fn tables() -> Option<&'static LootTables> {
    static TABLES: OnceLock<Option<LootTables>> = OnceLock::new();
    let load = || data().map(|dir| LootTables::load(&dir).expect("every vanilla table loads"));
    TABLES.get_or_init(load).as_ref()
}

/// The drops of `seeds` rolls of a table, counted by item.
pub(crate) fn totals(
    tables: &LootTables,
    table: &str,
    context: &LootContext<'_>,
    seeds: i64,
) -> Totals {
    let table = tables.get(table).expect("the table");
    let mut roller = tables.roller();
    let mut out = Vec::new();
    for seed in 1..=seeds {
        roller.roll(table, context, &mut LegacyRandom::new(seed), &mut out);
    }
    let mut counts = Totals::new();
    for stack in out {
        *counts.entry(stack.item.to_string()).or_default() += stack.count;
    }
    counts
}

pub(crate) type Totals = BTreeMap<String, i32>;

pub(crate) fn count(totals: &Totals, item: &str) -> i32 {
    totals
        .get(&format!("minecraft:{item}"))
        .copied()
        .unwrap_or(0)
}
