//! The `redstone` costs: long lines and many clocks, at growing sizes. The time per active
//! component should stay flat (linear cost).
//!
//! The host is the in-memory one of the tests, so the figures include its block map and queues.

#![allow(
    clippy::unwrap_used,
    missing_docs,
    reason = "a benchmark; the macros of criterion declare undocumented items"
)]

#[path = "../tests/it/vanilla/redstone/common/mod.rs"]
mod common;

use std::rc::Rc;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use orewyn::vanilla::redstone::Pushing;
use orewyn_shared::world::{BlockPos, BlockRegistry};

use common::{Fact, Facts, World, registry};

/// Active components in one line or clock.
const LINE: usize = 16;
const CLOCK: usize = 4;

fn world(registry: &Rc<BlockRegistry>) -> World {
    let mut facts = Facts::default();
    let solid = Fact {
        conductor: true,
        sturdy: (1 << 18) - 1,
        analog: None,
        instrument: 0,
        pushing: Pushing::default(),
    };
    facts.insert("minecraft:stone", solid);
    World::new(Rc::clone(registry), &facts)
}

fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos { x, y, z }
}

fn place(w: &mut World, x: i32, z: i32, state: &str) {
    w.set(at(x, 63, z), w.parse("minecraft:stone"));
    let state = w.parse(state);
    w.place(at(x, 64, z), state);
}

/// Lines of a lever, 15 dust and a lamp, three blocks apart.
fn lines(w: &mut World, count: i32) {
    for n in 0..count {
        let z = n * 3;
        place(w, 0, z, "minecraft:lever[face=floor]");
        for x in 1..=15 {
            place(w, x, z, "minecraft:redstone_wire");
        }
        place(w, 16, z, "minecraft:redstone_lamp");
    }
}

/// Comparator clocks in subtract mode, each two ticks on and two off.
fn clocks(w: &mut World, count: i32) {
    for n in 0..count {
        let z = n * 4;
        place(w, 0, z, "minecraft:redstone_wire");
        place(w, 1, z, "minecraft:comparator[facing=west,mode=subtract]");
        place(w, 2, z, "minecraft:redstone_wire");
        place(w, 2, z + 1, "minecraft:redstone_wire");
        place(w, 1, z + 1, "minecraft:redstone_wire");
        place(w, -1, z, "minecraft:redstone_block");
    }
}

fn bench(c: &mut Criterion) {
    let registry = Rc::new(registry());
    let mut group = c.benchmark_group("redstone");
    group.sample_size(10);
    for components in [100_usize, 1_000, 10_000, 100_000] {
        group.throughput(Throughput::Elements(components as u64));
        let mut w = world(&registry);
        let count = i32::try_from(components / LINE).unwrap();
        lines(&mut w, count);
        group.bench_function(BenchmarkId::new("line_switch", components), |b| {
            b.iter(|| {
                for n in 0..count {
                    w.use_block(at(0, 64, n * 3));
                }
                for _ in 0..4 {
                    w.step();
                }
            });
        });
        let mut w = world(&registry);
        clocks(&mut w, i32::try_from(components / CLOCK).unwrap());
        // Two ticks are half a period: each clock switches once.
        group.bench_function(BenchmarkId::new("clock_two_ticks", components), |b| {
            b.iter(|| {
                w.step();
                w.step();
            });
        });
    }
    group.finish();
}

criterion_group!(benches, bench);
criterion_main!(benches);
