//! The end spikes and the end platform against the vanilla server
//! (`reference/EndSpikeReference.java`): the spikes of three seeds and a hash of the blocks each
//! feature leaves in a region of stone.

use std::path::Path;
use std::sync::Arc;

use serde_json::json;

use super::{Ctx, Feature};
use crate::vanilla::worldgen::biome::ChunkBiomes;
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::end::{EndSpike, spikes};
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::region::{ChunkData, Region, Shared};
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};
use crate::vanilla::worldgen::state::Anchors;
use orewyn_shared::world::Dimension;

const MIN_Y: i32 = Dimension::OVERWORLD.min_y;
const HEIGHT: i32 = Dimension::OVERWORLD.height;

const REFERENCE: &str = include_str!("../../../../../reference/vanilla/end_spike.txt");

fn lines(kind: &'static str) -> impl Iterator<Item = Vec<&'static str>> {
    REFERENCE
        .lines()
        .map(|l| l.split(' ').collect::<Vec<_>>())
        .filter(move |w| w[0] == kind)
}

fn spike_of(words: &[&str]) -> EndSpike {
    let int = |i: usize| words[i].parse().unwrap();
    EndSpike {
        center_x: int(2),
        center_z: int(3),
        radius: int(4),
        height: int(5),
        guarded: words[6] == "true",
    }
}

#[test]
fn spikes_match_the_server() {
    let all: Vec<Vec<&str>> = lines("spike").collect();
    assert_eq!(all.len(), 30);
    for of_seed in all.chunks(10) {
        let seed = of_seed[0][1].parse().unwrap();
        let expected: Vec<EndSpike> = of_seed.iter().map(|w| spike_of(w)).collect();
        assert_eq!(spikes(seed).to_vec(), expected, "seed {seed}");
    }
}

fn library() -> Option<Library> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.exists() {
        eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
        return None;
    }
    let shared = Arc::new(Shared::load(&dir).unwrap());
    Some(Library::new(shared, WorldgenData::new(&dir)))
}

/// The 3 by 3 chunks around `center`, filled with stone.
fn stone_region(lib: &Library, seed: i64, center: (i32, i32)) -> Region {
    let stone = lib
        .shared
        .registry
        .default_state("minecraft:stone")
        .unwrap();
    let mut region = Region::new(
        Arc::clone(&lib.shared),
        seed,
        Dimension::OVERWORLD,
        Anchors::OVERWORLD,
    );
    region.center = center;
    for dx in -1..=1 {
        for dz in -1..=1 {
            let pos = (center.0 + dx, center.1 + dz);
            let biomes = ChunkBiomes::new(pos, (MIN_Y, HEIGHT), 0, |_, _, _| {
                Arc::from("minecraft:the_end")
            });
            let states = vec![stone; HEIGHT as usize * 256];
            region.insert(pos, ChunkData::new(states, Arc::new(biomes)));
        }
    }
    region
}

/// The hash of the state IDs of a box, in the order of the Java program.
fn hash(region: &Region, x: [i32; 2], y: [i32; 2], z: [i32; 2]) -> i64 {
    let mut h = 0_i64;
    for x in x[0]..=x[1] {
        for y in y[0]..=y[1] {
            for z in z[0]..=z[1] {
                h = h
                    .wrapping_mul(31)
                    .wrapping_add(i64::from(region.get(x, y, z)));
            }
        }
    }
    h
}

#[test]
fn spike_blocks_match_the_server() {
    let Some(lib) = library() else { return };
    let config = json!({"type": "minecraft:end_spike", "spikes": []});
    let feature = Feature::parse(&lib, &config).unwrap();
    for words in lines("spike") {
        let seed = words[1].parse().unwrap();
        let spike = spike_of(&words);
        let chunk = (spike.center_x >> 4, spike.center_z >> 4);
        let mut region = stone_region(&lib, seed, chunk);
        let mut random = WorldgenRandom::new(seed);
        let mut ctx = Ctx {
            region: &mut region,
            random: &mut random,
            lib: &lib,
        };
        assert!(feature.place(&mut ctx, [chunk.0 * 16, 0, chunk.1 * 16]));
        let (x, z, r) = (spike.center_x, spike.center_z, spike.radius);
        let top = spike.height + 10;
        assert_eq!(
            hash(&region, [x - r, x + r], [0, top], [z - r, z + r]),
            words[7].parse::<i64>().unwrap(),
            "{words:?}"
        );
        // One yaw is drawn for each spike whose axis is in the chunk, and nothing else.
        let mut expected = WorldgenRandom::new(seed);
        for s in spikes(seed) {
            if s.is_center_within_chunk(chunk.0 * 16, chunk.1 * 16) {
                expected.next_float();
            }
        }
        assert_eq!(random.next_long(), expected.next_long(), "{words:?}");
    }
}

#[test]
fn platform_blocks_match_the_server() {
    let Some(lib) = library() else { return };
    let feature = Feature::parse(&lib, &json!({"type": "minecraft:end_platform"})).unwrap();
    let mut region = stone_region(&lib, 0, (6, 0));
    let mut random = WorldgenRandom::new(0);
    let mut ctx = Ctx {
        region: &mut region,
        random: &mut random,
        lib: &lib,
    };
    assert!(feature.place(&mut ctx, [100, 49, 0]));
    let expected = lines("platform").next().unwrap()[2].parse::<i64>().unwrap();
    assert_eq!(hash(&region, [98, 102], [48, 51], [-2, 2]), expected);
}
