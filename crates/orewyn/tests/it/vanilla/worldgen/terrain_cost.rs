//! The cost gate of the terrain step: allocations and allocated bytes for each chunk, which
//! do not depend on the load of the machine, against a budget. The time is printed only.
//! When a change lowers a figure, lower its budget.
//!
//! One test only: the counting allocator counts every thread of the test binary.

use std::alloc::System;
use std::path::Path;
use std::time::Instant;

use orewyn::vanilla::worldgen::terrain::TerrainGenerator;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

/// Allocations for one chunk.
const ALLOCATIONS: usize = 1_500;
/// Bytes allocated for one chunk, freed or not.
const BYTES: usize = 3_000_000;

#[test]
fn a_chunk_stays_within_its_allocation_budget() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.exists() {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    }
    let generator = TerrainGenerator::new(&dir, 1);
    assert!(generator.is_ok(), "the generator builds from the data");
    let Ok(generator) = generator else { return };
    // The first chunk fills the caches that later chunks share.
    assert!(generator.generate(100, 100).is_ok());
    let positions = [(0, 0), (1, 0), (0, 1), (1, 1)];
    let region = Region::new(ALLOC);
    let started = Instant::now();
    for (x, z) in positions {
        assert!(generator.generate(x, z).is_ok());
    }
    let time = started.elapsed() / 4;
    let change = region.change();
    let (allocations, bytes) = (change.allocations / 4, change.bytes_allocated / 4);
    eprintln!("for each chunk: {allocations} allocations, {bytes} bytes, {time:?}");
    assert!(allocations <= ALLOCATIONS, "{allocations} allocations");
    assert!(bytes <= BYTES, "{bytes} bytes");
}
