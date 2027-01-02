//! What a light update costs after a block change, on seed 1 terrain
//! ([performance](../../../../docs/design/performance.md#light-after-a-block-change)). The same
//! changes are written to `target/light-cost.bin`, which `crates/orewyn/java/LightCost.java`
//! runs with the vanilla engine.

mod initial;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use orewyn::vanilla::light::{LightProps, VanillaLighting};
use orewyn_model::clock::{Clock as _, SystemClock};
use orewyn_model::model::lighting::Lighting;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::provider::NeighbourRef;
use orewyn_shared::world::{Chunk, ChunkPos, DimensionType};

use crate::common::reference::find;
use crate::common::{flat, vanilla};

const ROUNDS: u32 = 2000;

/// A change of one block and the state it gets.
type Change = (Pos, u32);

struct Case {
    name: &'static str,
    /// Made before the timing starts.
    setup: Vec<Change>,
    /// One round makes `there` and then `back`, each with one update.
    there: Vec<Change>,
    back: Vec<Change>,
}

struct World {
    chunks: Vec<Chunk>,
    lighting: VanillaLighting,
}

impl World {
    fn chunk_mut(&mut self, pos: ChunkPos) -> &mut Chunk {
        self.chunks.iter_mut().find(|c| c.pos == pos).unwrap()
    }

    fn block(&self, [x, y, z]: Pos) -> u32 {
        let pos = ChunkPos::of_block(x, z);
        let chunk = self.chunks.iter().find(|c| c.pos == pos).unwrap();
        chunk.block(x, y, z).unwrap()
    }

    /// Lights every chunk from those around it.
    fn light(&mut self) {
        let lights: Vec<_> = self
            .chunks
            .iter()
            .map(|c| {
                let near = self.chunks.iter().filter_map(|chunk| {
                    let dx = i8::try_from(chunk.pos.x - c.pos.x).ok()?;
                    let dz = i8::try_from(chunk.pos.z - c.pos.z).ok()?;
                    let beside = dx.abs() <= 1 && dz.abs() <= 1 && (dx, dz) != (0, 0);
                    beside.then_some(NeighbourRef { dx, dz, chunk })
                });
                self.lighting
                    .light_chunk(c, &near.collect::<Vec<_>>())
                    .unwrap()
            })
            .collect();
        for (chunk, light) in self.chunks.iter_mut().zip(lights) {
            chunk.light = light.into();
        }
    }

    /// Makes the changes and returns the time of the update, with writing the sections.
    fn apply(&mut self, changes: &[Change]) -> Duration {
        for &([x, y, z], state) in changes {
            let chunk = self.chunk_mut(ChunkPos::of_block(x, z));
            chunk.set_block(x, y, z, state).unwrap();
        }
        let positions: Vec<Pos> = changes.iter().map(|(pos, _)| *pos).collect();
        let start = SystemClock.now();
        let refs: Vec<&Chunk> = self.chunks.iter().collect();
        let sections = self.lighting.update(&refs, &positions);
        for section in sections {
            let light = self.chunk_mut(section.chunk).light.make_mut();
            let layer = if section.sky {
                &mut light.sky
            } else {
                &mut light.block
            };
            layer[section.index] = section.light;
        }
        SystemClock.since(start)
    }
}

/// The four cases around the middle of the chunk `(cx, cz)`.
fn cases(world: &World, (cx, cz): (i32, i32)) -> Vec<Case> {
    let (x, z) = (cx * 16 + 8, cz * 16 + 8);
    let state = |name: &str| flat::registry().state_id(name, &[]).unwrap();
    let (air, stone) = (state("minecraft:air"), state("minecraft:stone"));
    let top = (-64..320).rev().find(|&y| world.block([x, y, z]) != air);
    let above = top.unwrap() + 1;
    let one = |pos, new: u32, old: u32| (vec![(pos, new)], vec![(pos, old)]);
    let (torch, no_torch) = one([x, above, z], state("minecraft:torch"), air);
    let (block, broken) = one([x, above, z], stone, air);
    // A shaft of 32 blocks with a lid, which the timed change takes off and puts back.
    let shaft = (above - 32..above).map(|y| ([x, y, z], air));
    let lid = [x, above - 1, z];
    let (open, shut) = one(lid, air, stone);
    // A cube of 8 blocks to each side across the surface, emptied and put back.
    let cube: Vec<Pos> = (0..512)
        .map(|i| [x - 4 + i % 8, above - 6 + i / 64, z - 4 + i / 8 % 8])
        .collect();
    let case = |name, setup, there, back| Case {
        name,
        setup,
        there,
        back,
    };
    vec![
        case("torch placed and removed", Vec::new(), torch, no_torch),
        case("block placed and broken", Vec::new(), block, broken),
        case(
            "column opened and shut",
            shaft.chain([(lid, stone)]).collect(),
            open,
            shut,
        ),
        case(
            "512 changes in one chunk",
            Vec::new(),
            cube.iter().map(|&p| (p, air)).collect(),
            cube.iter().map(|&p| (p, world.block(p))).collect(),
        ),
    ]
}

fn write_changes(out: &mut Vec<u8>, changes: &[Change]) {
    out.extend(u32::try_from(changes.len()).unwrap().to_be_bytes());
    for &([x, y, z], state) in changes {
        for v in [x, y, z] {
            out.extend(v.to_be_bytes());
        }
        out.extend(state.to_be_bytes());
    }
}

/// The blocks of the chunks, as `LightCost` reads them.
fn write_blocks(out: &mut Vec<u8>, (cx, cz): (i32, i32), chunks: &[Chunk]) {
    out.extend(cx.to_be_bytes());
    out.extend(cz.to_be_bytes());
    for chunk in chunks {
        let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
        for i in 0..24 * 4096 {
            let (x, y, z) = (x0 + i % 16, -64 + i / 256, z0 + i / 16 % 16);
            out.extend(chunk.block(x, y, z).unwrap().to_be_bytes());
        }
    }
}

#[test]
#[ignore = "a measurement: run it in a release build on a quiet machine"]
fn light_cost() {
    let references = find(DimensionType::OVERWORLD, "terrain");
    let reference = references.iter().find(|r| r.seed == 1).expect(
        "record it with `cargo xtask reference-chunks --accept-eula --set terrain --seed 1`",
    );
    let report = std::fs::read_to_string(vanilla::dir().join("reports/light.json")).unwrap();
    let props = LightProps::from_report(&report).unwrap();
    // The chunk of the world spawn, which is on land.
    let (cx, cz) = (10, 10);
    let mut world = World {
        chunks: (cz - 1..=cz + 1)
            .flat_map(|z| (cx - 1..=cx + 1).map(move |x| (x, z)))
            .map(|(x, z)| reference.chunk(x, z))
            .collect(),
        lighting: VanillaLighting::new(Arc::new(props)),
    };
    world.light();
    let cases = cases(&world, (cx, cz));
    let mut file = Vec::new();
    write_blocks(&mut file, (cx, cz), &world.chunks);
    file.extend(u32::try_from(cases.len()).unwrap().to_be_bytes());
    for case in &cases {
        file.extend(u16::try_from(case.name.len()).unwrap().to_be_bytes());
        file.extend(case.name.as_bytes());
        for changes in [&case.setup, &case.there, &case.back] {
            write_changes(&mut file, changes);
        }
    }
    let target = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/light-cost.bin");
    std::fs::write(target, file).unwrap();
    for case in &cases {
        world.apply(&case.setup);
        let mut spent = Duration::ZERO;
        for round in 0..ROUNDS + ROUNDS / 4 {
            let took = world.apply(&case.there) + world.apply(&case.back);
            // The first rounds warm the caches.
            if round >= ROUNDS / 4 {
                spent += took;
            }
        }
        let micros = spent.as_secs_f64() * 1e6 / f64::from(ROUNDS);
        eprintln!("{}: Orewyn {micros:.1} us", case.name);
    }
}
