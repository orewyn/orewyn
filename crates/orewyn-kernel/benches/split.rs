//! What it costs to split the entities of 8 worlds by world and put them back. Run with
//! `cargo bench -p orewyn-kernel --bench split`.

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use orewyn_kernel::MobWorlds;

fn split(criterion: &mut Criterion) {
    for mobs in [100, 1_000] {
        let mut worlds = MobWorlds::new(8, mobs);
        criterion.bench_function(&format!("split/8 worlds of {mobs} mobs"), |b| {
            b.iter(|| black_box(&mut worlds).split_and_join());
        });
    }
}

criterion_group!(benches, split);
criterion_main!(benches);
