//! What the view costs the kernel after an intake that changed nothing that plugins read:
//! the same for 1 player and for 200. Run with `cargo bench -p orewyn-kernel --bench views`.

use criterion::{Criterion, criterion_group, criterion_main};
use orewyn_kernel::IdleView;

fn idle(c: &mut Criterion) {
    let mut group = c.benchmark_group("view of an intake that changes nothing");
    for players in [1, 200] {
        let view = IdleView::new(players);
        group.bench_function(format!("{players} players"), |b| b.iter(|| view.publish()));
    }
    group.finish();
}

criterion_group!(benches, idle);
criterion_main!(benches);
