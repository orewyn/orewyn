//! The time of the terrain step over the chunks of `reference/JavaBench.java`, to compare with
//! vanilla on the same machine. A measurement, not a check:
//! `cargo test --release -p orewyn-vanilla --test worldgen terrain_time -- --ignored --nocapture`.
//! `OREWYN_BENCH_THREADS` and `OREWYN_BENCH_ROUNDS` are the two arguments of `JavaBench`.

use std::path::Path;
use std::sync::Barrier;
use std::time::Instant;

use orewyn::vanilla::worldgen::terrain::TerrainGenerator;

/// The side of an area, in chunks.
const SIDE: i32 = 8;

fn setting(name: &str, default: i32) -> i32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn area(generator: &TerrainGenerator, round: i32, thread: i32) {
    let x0 = (round % 5) * 100 + thread * 3000;
    for x in x0..x0 + SIDE {
        for z in 0..SIDE {
            assert!(generator.generate(x, z).is_ok());
        }
    }
}

#[test]
#[ignore = "a measurement, not a check"]
fn terrain_time() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.exists() {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    }
    let threads = setting("OREWYN_BENCH_THREADS", 1).max(1);
    let generators_wanted = usize::try_from(threads).unwrap_or(1);
    let rounds = setting("OREWYN_BENCH_ROUNDS", 10);
    // A generator for each thread, as the provider has one for each worker. All threads
    // start each round together.
    let gate = Barrier::new(generators_wanted);
    std::thread::scope(|s| {
        for thread in 0..threads {
            let (dir, gate) = (&dir, &gate);
            s.spawn(move || {
                let generator = TerrainGenerator::new(dir, 1);
                assert!(generator.is_ok(), "the generator builds from the data");
                let Ok(generator) = generator else { return };
                for round in 0..rounds {
                    gate.wait();
                    let started = Instant::now();
                    area(&generator, round, thread);
                    gate.wait();
                    if thread == 0 {
                        let chunks = f64::from(SIDE * SIDE * threads);
                        let each = started.elapsed().as_secs_f64() * 1000.0 / chunks;
                        eprintln!("wall {each:.2} ms/chunk");
                    }
                }
            });
        }
    });
}
