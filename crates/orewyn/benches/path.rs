//! Benchmark: a batch of 100, 1,000 and 10,000 path requests on a field with
//! walls. Run with `cargo bench -p orewyn-kernel --bench path`. The cost must
//! grow linearly.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    reason = "a benchmark prints"
)]

use std::hint::black_box;
use std::time::Instant;

use orewyn::kernel::path::{MapWorld, Mode, Mover, PathRequest, PathService};
use orewyn::kernel::{EntityId, Pool};
use orewyn_shared::world::BlockPos;

const SIDE: i32 = 128;

/// A floor with short walls every few blocks.
fn field() -> MapWorld {
    let floor = vec!["#".repeat(128); 128];
    let walls: Vec<String> = (0..SIDE)
        .map(|z| {
            (0..SIDE)
                .map(|x| if x % 8 == 4 && z % 6 != 0 { '#' } else { '.' })
                .collect()
        })
        .collect();
    let floor: Vec<&str> = floor.iter().map(String::as_str).collect();
    let walls: Vec<&str> = walls.iter().map(String::as_str).collect();
    MapWorld::new(&[&floor, &walls, &walls])
}

/// A zombie-sized walker with a target 10 blocks east and a few south.
fn request(i: i32) -> PathRequest {
    let x = (i * 13) % (SIDE - 14) / 8 * 8 + 1;
    let z = (i * 29) % (SIDE - 10);
    let pos = [f64::from(x) + 0.5, 1.0, f64::from(z) + 0.5];
    PathRequest {
        entity: EntityId(u64::try_from(i).unwrap()),
        mover: Mover::new(Mode::Walk, pos, 0.6, 1.95),
        targets: vec![BlockPos {
            x: x + 10,
            y: 1,
            z: z + i % 7,
        }],
        reach: 0,
    }
}

fn main() {
    let world = field();
    for workers in [1, 4] {
        let pool = Pool::new(workers).unwrap();
        for count in [100, 1_000, 10_000] {
            let runs = (10_000 / count).max(3);
            let mut work = 0u64;
            let mut taken = 0u128;
            for _ in 0..runs {
                // No cache: every request is searched.
                let mut service = PathService::new(20_000, 0);
                for i in 0..count {
                    service.submit(request(i)).unwrap();
                }
                let started = Instant::now();
                let done = service.run(&world, &pool, u64::MAX);
                taken += started.elapsed().as_nanos();
                work = done.iter().map(|o| u64::from(o.work)).sum();
                black_box(done);
            }
            let ns = taken as f64 / f64::from(runs);
            println!(
                "{workers} workers, {count:>6} requests: {:>8.2} ms, {:>7.0} ns per request, {:>6.1} nodes per request, {:>6.0} ns per node",
                ns / 1.0e6,
                ns / f64::from(count),
                work as f64 / f64::from(count),
                ns / work as f64
            );
        }
    }
}
