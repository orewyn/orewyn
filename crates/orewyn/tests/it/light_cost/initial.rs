//! What the first light of a chunk costs, on seed 1 terrain in three places
//! ([performance](../../../../../docs/design/performance.md#lighting-chunk-packets-and-region-files)).
//! The chunks are written to `target/light-<place>.bin`, which
//! `crates/orewyn/java/LightBench.java` lights with the vanilla engine.

use std::path::Path;
use std::sync::Arc;

use orewyn::vanilla::light::{LightProps, VanillaLighting};
use orewyn_model::clock::{Clock as _, SystemClock};
use orewyn_shared::world::provider::NeighbourRef;
use orewyn_shared::world::{Chunk, DimensionType};

use crate::common::reference::find;
use crate::common::vanilla;

/// Chunks along each side of a terrain. The chunks on the edge are neighbours only.
const SIDE: i32 = 8;
const ROUNDS: usize = 200;
/// The terrains, by the chunk where each starts.
const PLACES: [(&str, i32, i32); 3] = [("ocean", 0, 0), ("land", 20, 20), ("coast", 150, -20)];

fn dump(chunks: &[Chunk], path: &Path) {
    let mut out = SIDE.to_be_bytes().to_vec();
    for s in chunks.iter().flat_map(|c| &c.sections) {
        for i in 0..4096 {
            out.extend(s.blocks.get(i).to_be_bytes());
        }
    }
    std::fs::write(path, out).unwrap();
}

#[test]
#[ignore = "a measurement: run it in a release build on a quiet machine"]
fn initial_light_cost() {
    let references = find(DimensionType::OVERWORLD, "terrain");
    let reference = references
        .iter()
        .find(|r| r.seed == 1)
        .expect("record seed 1");
    let report = std::fs::read_to_string(vanilla::dir().join("reports/light.json")).unwrap();
    let lighting = VanillaLighting::new(Arc::new(LightProps::from_report(&report).unwrap()));
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    for (name, x0, z0) in PLACES {
        let chunks: Vec<Chunk> = (z0..z0 + SIDE)
            .flat_map(|z| (x0..x0 + SIDE).map(move |x| (x, z)))
            .map(|(x, z)| reference.chunk(x, z))
            .collect();
        dump(&chunks, &target.join(format!("light-{name}.bin")));
        let inner: Vec<(&Chunk, Vec<NeighbourRef<'_>>)> = chunks
            .iter()
            .filter(|c| {
                (x0 + 1..x0 + SIDE - 1).contains(&c.pos.x)
                    && (z0 + 1..z0 + SIDE - 1).contains(&c.pos.z)
            })
            .map(|c| {
                let near = chunks.iter().filter_map(|chunk| {
                    let dx = i8::try_from(chunk.pos.x - c.pos.x).ok()?;
                    let dz = i8::try_from(chunk.pos.z - c.pos.z).ok()?;
                    let beside = dx.abs() <= 1 && dz.abs() <= 1 && (dx, dz) != (0, 0);
                    beside.then_some(NeighbourRef { dx, dz, chunk })
                });
                (c, near.collect())
            })
            .collect();
        let best = (0..ROUNDS)
            .map(|_| {
                let start = SystemClock.now();
                for (c, near) in &inner {
                    std::hint::black_box(lighting.light_chunk(c, near).unwrap());
                }
                SystemClock.since(start)
            })
            .min()
            .unwrap();
        let micros = best.as_secs_f64() * 1e6 / f64::from(u32::try_from(inner.len()).unwrap());
        eprintln!("light, {name}: {micros:.1} us for each chunk");
    }
}
