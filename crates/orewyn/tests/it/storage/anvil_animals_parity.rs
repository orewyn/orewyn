//! The animals of generation: orewyn places them in the chunks that the vanilla server
//! generated (`cargo xtask reference-chunks --accept-eula --entities`), and each must be of the
//! type, at the position and with the heading that the server saved.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "a test file"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::entity::EntityChunk;
use orewyn::vanilla::physics::VanillaPhysics;
use orewyn::vanilla::spawning::{Category, VanillaSpawning};
use orewyn::vanilla::worldgen::stem::Stem;
use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::border::Bounds;
use orewyn_shared::world::spawning::{Cycle, SpawnView, Spawning};
use orewyn_shared::world::{Chunk, ChunkPos, HeightmapKind};

use crate::storage::common::recordings;
use crate::storage::parity::{self, Case};

/// The chunks of one recording, read as the kernel reads its own.
struct Recorded {
    chunks: BTreeMap<(i32, i32), Chunk>,
}

impl Recorded {
    fn chunk(&self, x: i32, z: i32) -> Option<&Chunk> {
        self.chunks.get(&(x >> 4, z >> 4))
    }
}

impl BlockView for Recorded {
    fn state(&self, [x, y, z]: [i32; 3]) -> Option<u32> {
        self.chunk(x, z)?.block(x, y, z)
    }

    fn biome(&self, [x, y, z]: [i32; 3]) -> Option<u32> {
        self.chunk(x, z)?.biome(x, y, z)
    }

    fn light(&self, [x, y, z]: [i32; 3]) -> Option<(u8, u8)> {
        let chunk = self.chunk(x, z)?;
        Some((
            chunk.light_at(true, x, y, z)?,
            chunk.light_at(false, x, y, z)?,
        ))
    }

    fn dimension_type(&self) -> &'static str {
        "minecraft:overworld"
    }
}

impl SpawnView for Recorded {
    fn top(&self, x: i32, z: i32) -> Option<i32> {
        self.surface(x, z, HeightmapKind::WorldSurface)
    }

    fn surface(&self, x: i32, z: i32, kind: HeightmapKind) -> Option<i32> {
        let chunk = self.chunk(x, z)?;
        let at = |v: i32| usize::try_from(v & 15).ok();
        let height = chunk.heightmaps.get(kind, at(x)?, at(z)?)?;
        Some(i32::from(height) + self.min_y())
    }

    fn min_y(&self) -> i32 {
        -64
    }

    fn max_y(&self) -> i32 {
        319
    }
}

/// One animal: its type and the bits of its position and heading.
type Animal = (String, [u64; 3], u32);

/// The full chunks of a recording, and the animals that the server saved in each.
fn read(
    case: &Case,
    dir: &Path,
    spawning: &VanillaSpawning,
) -> (Recorded, BTreeMap<(i32, i32), BTreeSet<Animal>>) {
    let world = WorldFolder::new(dir);
    let mut regions = world.dimension("minecraft:overworld", false).unwrap();
    let mut entities = world.entities("minecraft:overworld", false).unwrap();
    let mut chunks = BTreeMap::new();
    let mut animals = BTreeMap::new();
    for (x, z) in regions.chunks().unwrap() {
        let nbt = regions.read_nbt(x, z).unwrap().unwrap();
        if nbt
            .get("Status")
            .or_else(|| nbt.get("status"))
            .unwrap()
            .as_str()
            != Some("minecraft:full")
        {
            continue;
        }
        chunks.insert((x, z), case.codec.decode(&nbt).unwrap());
        let mut here = BTreeSet::new();
        if let Some(nbt) = entities.read_nbt(x, z).unwrap() {
            for entity in EntityChunk::decode(&nbt, "reference").unwrap().entities {
                let id = entity.id.unwrap().replace("minecraft:", "");
                // Ocelots are placed by a random that no run repeats.
                if spawning.category(&id) != Some(Category::Creature) || id == "ocelot" {
                    continue;
                }
                let pos = entity.base.pos.unwrap().map(f64::to_bits);
                let yaw = entity.base.rotation.unwrap()[0].to_bits();
                here.insert((id, pos, yaw));
            }
        }
        animals.insert((x, z), here);
    }
    (Recorded { chunks }, animals)
}

#[test]
fn new_chunks_get_the_animals_that_vanilla_places() {
    let Some(data) = parity::vanilla_dir() else {
        return;
    };
    let seeds: Vec<_> = std::fs::read_dir(data.join("reference-animals"))
        .into_iter()
        .flatten()
        .flatten()
        .collect();
    if seeds.is_empty() {
        recordings::skip(
            "no animal reference (run `cargo xtask reference-chunks --accept-eula --entities`)",
        );
        return;
    }
    let case = parity::case(&data, Stem::OVERWORLD, "features");
    let blocks = Arc::new(case.codec.registries.blocks.clone());
    let report = std::fs::read_to_string(data.join("reports/collision.json")).unwrap();
    let physics = Arc::new(VanillaPhysics::from_report(&report, &blocks).unwrap());
    let spawning =
        VanillaSpawning::load(&data, blocks, &case.codec.registries.biomes, physics).unwrap();
    let (mut total, mut wrong) = (0, Vec::new());
    for entry in seeds {
        let seed: i64 = entry.file_name().to_str().unwrap().parse().unwrap();
        let (recorded, animals) = read(&case, &entry.path(), &spawning);
        for ((x, z), want) in animals {
            // The biome of a chunk's corner reads the chunks around it.
            let around = (-1..=1).flat_map(|dx| (-1..=1).map(move |dz| (x + dx, z + dz)));
            if !around
                .into_iter()
                .all(|at| recorded.chunks.contains_key(&at))
            {
                continue;
            }
            let cycle = Cycle {
                seed,
                tick: 0,
                day_time: 0,
                players: &[],
                mobs: &[],
                rules: &[],
                bodies: &[],
                chunks: &[],
                spawn_point: None,
                border: Bounds {
                    min_x: -3.0e7,
                    min_z: -3.0e7,
                    max_x: 3.0e7,
                    max_z: 3.0e7,
                },
                monsters: false,
            };
            let got: BTreeSet<Animal> = spawning
                .generation(&recorded, &cycle, ChunkPos { x, z })
                .into_iter()
                .filter(|m| m.kind != "ocelot")
                .map(|m| (m.kind, m.position.map(f64::to_bits), m.yaw.to_bits()))
                .collect();
            total += want.len();
            if got != want {
                let show = |set: &BTreeSet<Animal>, other: &BTreeSet<Animal>| {
                    set.difference(other)
                        .map(|(k, p, _)| format!("{k} {:?}", p.map(f64::from_bits)))
                        .collect::<Vec<_>>()
                };
                wrong.push(format!(
                    "seed {seed} chunk {x} {z}: missing {:?}, extra {:?}",
                    show(&want, &got),
                    show(&got, &want)
                ));
            }
        }
    }
    assert!(total > 0, "the recording holds no animal");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
