//! What it costs to collect the changed blocks of a tick by chunk. Run with
//! `cargo bench -p orewyn-kernel --bench changed`.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use orewyn_kernel::blocks::bench::Edit;

fn changed(criterion: &mut Criterion) {
    for count in [100, 1_000, 10_000] {
        let edit = Edit::new(count);
        criterion.bench_function(&format!("changed/{count} blocks in 16 chunks"), |b| {
            b.iter(|| black_box(&edit).collect());
        });
    }
}

criterion_group!(benches, changed);
criterion_main!(benches);
