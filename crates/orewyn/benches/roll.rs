//! The cost of rolling tables, the hot path of block and mob drops.

#![allow(
    missing_docs,
    clippy::expect_used,
    reason = "a benchmark has no public items and fails with a message"
)]

use std::hint::black_box;
use std::path::Path;

use criterion::{Criterion, criterion_group, criterion_main};
use orewyn::vanilla::loot::{BlockState, ItemStack, LootContext, LootTables, id};
use orewyn::vanilla::worldgen::random::LegacyRandom;

/// The tables, as in `reference/LootReference.java bench`.
const TABLES: [&str; 4] = [
    "minecraft:blocks/oak_leaves",
    "minecraft:entities/zombie",
    "minecraft:chests/simple_dungeon",
    "minecraft:chests/end_city_treasure",
];

fn roll(c: &mut Criterion) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    let tables = LootTables::load(&dir).expect("run `cargo xtask extract-data` first");
    let tool = ItemStack::new(id("shears"), 1);
    let context = LootContext {
        tool: Some(&tool),
        block_state: Some(BlockState {
            block: "minecraft:oak_leaves",
            properties: &[],
        }),
        ..LootContext::default()
    };
    for name in TABLES {
        let table = tables.get(name).expect("the table");
        let mut roller = tables.roller();
        let mut random = LegacyRandom::new(1);
        let mut out = Vec::new();
        c.bench_function(name, |b| {
            b.iter(|| {
                out.clear();
                roller.roll(table, &context, &mut random, &mut out);
                black_box(out.len());
            });
        });
    }
}

criterion_group!(benches, roll);
criterion_main!(benches);
