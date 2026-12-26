//! How long a chunk takes to generate; run by hand.

use super::*;

/// CPU for each chunk of the provider, one core and then all cores:
/// `cargo test --release -p orewyn-vanilla chunk_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn chunk_cost() {
    use std::time::Instant;
    let Some((g, blocks, biomes)) = setup() else {
        return;
    };
    let g = Arc::new(g);
    let world = WorldCtx {
        world: "minecraft:overworld".into(),
        seed: 1,
        structures: true,
        dimension: "minecraft:overworld".to_owned(),
        preset: orewyn_shared::world::Preset::Normal,
    };
    // A block of neighbouring chunks, as a player's view is.
    let positions: Vec<(i32, i32)> = (0..8)
        .flat_map(|x| (0..4).map(move |z| (x - 4, z - 2)))
        .collect();
    // The first chunk of a worker builds its generator; time it apart.
    let started = Instant::now();
    g.generate(
        &world,
        empty(&blocks, &biomes, 100, 100),
        Status::Carvers,
        &[],
    )
    .unwrap();
    eprintln!(
        "first chunk of a worker, with the generator built: {:?}",
        started.elapsed()
    );
    let started = Instant::now();
    for &(x, z) in &positions {
        g.generate(&world, empty(&blocks, &biomes, x, z), Status::Carvers, &[])
            .unwrap();
    }
    let one = started.elapsed() / u32::try_from(positions.len()).unwrap();
    eprintln!(
        "one core: {one:?} for each chunk ({} chunks)",
        positions.len()
    );
    let workers = std::thread::available_parallelism().map_or(1, usize::from);
    let started = Instant::now();
    std::thread::scope(|s| {
        for w in 0..workers {
            let (g, world, blocks, biomes, positions) = (&g, &world, &blocks, &biomes, &positions);
            s.spawn(move || {
                for &(x, z) in positions {
                    g.generate(
                        world,
                        empty(blocks, biomes, x + 200 * (java::count(w) + 1), z),
                        Status::Carvers,
                        &[],
                    )
                    .unwrap();
                }
            });
        }
    });
    let total = started.elapsed();
    let chunks = u32::try_from(positions.len() * workers).unwrap();
    eprintln!(
        "{workers} workers: {:?} wall for each chunk, {:?} of one worker per chunk",
        total / chunks,
        total / u32::try_from(positions.len()).unwrap()
    );
}
