//! Benchmark: one box query in a world with 50, 800 and 5,000 mobs, of which the same ten
//! are near the box. `read_all` reads every entity, as the steps did before; `near` asks the
//! sections. Run with `cargo bench -p orewyn --bench entity_boxes`.

use std::hint::black_box;

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use orewyn::kernel::entities::MeasuredEntities;
use orewyn_shared::world::physics::Aabb;

/// Ten mobs at the box, and the rest one in each 8 by 8 blocks far from it.
fn world(count: u32) -> MeasuredEntities {
    let near = (0..10).map(|i| [f64::from(i), 64.0, 0.0]);
    let far = (10..count).map(|i| {
        let [column, row] = [i % 70, i / 70].map(|n| f64::from(n) * 8.0);
        [1000.0 + column, 64.0, 1000.0 + row]
    });
    MeasuredEntities::new(near.chain(far))
}

fn boxes(c: &mut Criterion) {
    // The way of an arrow in one tick.
    let area = Aabb {
        min: [0.0, 64.0, -2.0].into(),
        max: [4.0, 66.0, 2.0].into(),
    };
    let mut group = c.benchmark_group("entity_box_query");
    for count in [50, 800, 5000] {
        let mut entities = world(count);
        group.bench_function(BenchmarkId::new("read_all", count), |b| {
            b.iter(|| entities.read_all(black_box(&area)));
        });
        group.bench_function(BenchmarkId::new("near", count), |b| {
            b.iter(|| entities.near(black_box(&area)));
        });
    }
    group.finish();
}

criterion_group!(benches, boxes);
criterion_main!(benches);
