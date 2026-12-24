//! `crevasse`, `template`, `fossil` and `sculk_patch` against the vanilla server's classes
//! (`reference/CarvedFeatureReference.java`): a hash of the blocks each leaves in a synthetic
//! world, and the next number of the random source.

use std::path::Path;
use std::sync::Arc;

use serde_json::{Value, json};

use super::{Ctx, Feature};
use crate::vanilla::worldgen::biome::ChunkBiomes;
use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::region::{ChunkData, Region, Shared};
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};

const MIN_Y: i32 = orewyn_shared::world::Dimension::OVERWORLD.min_y;
const HEIGHT: i32 = orewyn_shared::world::Dimension::OVERWORLD.height;

const REFERENCE: &str = include_str!("../../../../../reference/vanilla/carved_feature.txt");

/// The untouched world of a scene, as the Java program builds it.
#[derive(Clone, Copy)]
enum Scene {
    Ice,
    Sand,
    Stone,
    Cave,
    Reef,
}

impl Scene {
    fn block(self, x: i32, y: i32, z: i32) -> &'static str {
        let mix = (x * 31 + y * 17 + z * 11).rem_euclid(97);
        if matches!(self, Self::Cave) && (58..=63).contains(&y) && (x + z).rem_euclid(7) != 0 {
            return if mix == 0 {
                "minecraft:water"
            } else {
                "minecraft:air"
            };
        }
        if matches!(self, Self::Reef) {
            return if y > 63 {
                "minecraft:air"
            } else if y > 52 + (((x >> 2) + (z >> 2)) & 1) {
                "minecraft:water"
            } else {
                "minecraft:sand"
            };
        }
        let top = match self {
            Self::Ice => 90 + (((x >> 2) + (z >> 3)) & 3),
            Self::Sand | Self::Stone | Self::Cave | Self::Reef => 63,
        };
        if y > top {
            return "minecraft:air";
        }
        if mix == 0 {
            return "minecraft:water";
        }
        if (x * 13 + y * 29 + z * 23).rem_euclid(89) == 0 {
            return "minecraft:air";
        }
        match self {
            Self::Ice => "minecraft:packed_ice",
            Self::Sand | Self::Reef => "minecraft:sand",
            Self::Stone => "minecraft:stone",
            Self::Cave if y > 60 => "minecraft:stone",
            Self::Cave => "minecraft:deepslate",
        }
    }
}

fn region(lib: &Library, seed: i64, scene: Scene) -> Region {
    let mut region = Region::new(
        Arc::clone(&lib.shared),
        seed,
        orewyn_shared::world::Dimension::OVERWORLD,
        crate::vanilla::worldgen::state::Anchors::OVERWORLD,
    );
    region.center = (0, 0);
    let registry = &lib.shared.registry;
    for cx in -1..=1 {
        for cz in -1..=1 {
            let biomes = ChunkBiomes::new((cx, cz), (MIN_Y, HEIGHT), 0, |_, _, _| {
                Arc::from("minecraft:plains")
            });
            let mut states = Vec::with_capacity(HEIGHT as usize * 256);
            for y in MIN_Y..MIN_Y + HEIGHT {
                for z in 0..16 {
                    for x in 0..16 {
                        let name = scene.block(cx * 16 + x, y, cz * 16 + z);
                        states.push(registry.default_state(name).unwrap());
                    }
                }
            }
            region.insert((cx, cz), ChunkData::new(states, Arc::new(biomes)));
        }
    }
    region
}

fn hash(region: &Region) -> i64 {
    let mut h = 0_i64;
    for x in -16..=31 {
        for y in 20..=110 {
            for z in -16..=31 {
                h = h
                    .wrapping_mul(31)
                    .wrapping_add(i64::from(region.get(x, y, z)));
            }
        }
    }
    h
}

/// The scene, origin and configured feature of a reference line's name.
fn case(name: &str) -> (Scene, [i32; 3], Value) {
    if name == "crevasse" {
        return (Scene::Ice, [8, 90, 8], json!("minecraft:ice_crevasse"));
    }
    if let Some(id) = name.strip_prefix("template:") {
        let config = json!({"type": "minecraft:template",
            "templates": [{"data": {"id": id}, "weight": 1}]});
        return if id.starts_with("desert") {
            (Scene::Sand, [8, 62, 8], config)
        } else {
            (Scene::Stone, [8, 58, 8], config)
        };
    }
    if let Some(rest) = name.strip_prefix("named:") {
        let mut parts = rest.split(':');
        let (id, scene, y) = (parts.next(), parts.next(), parts.next());
        let scene = if scene == Some("reef") {
            Scene::Reef
        } else {
            Scene::Cave
        };
        let config = json!(format!("minecraft:{}", id.unwrap()));
        return (scene, [8, y.unwrap().parse().unwrap(), 8], config);
    }
    if let Some(rest) = name.strip_prefix("sculk:") {
        let (growth, scene) = rest.split_once(':').unwrap();
        let config = json!({"type": "minecraft:sculk_patch", "amount_per_charge": 32,
            "charge_count": 10, "growth_rounds": growth.parse::<i32>().unwrap(),
            "spread_attempts": 64, "spread_rounds": 1});
        return if scene == "cave" {
            (Scene::Cave, [8, 58, 8], config)
        } else {
            (Scene::Stone, [8, 64, 8], config)
        };
    }
    let id = name.strip_prefix("fossil:").unwrap();
    (Scene::Stone, [8, 64, 8], json!(format!("minecraft:{id}")))
}

fn check(prefix: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.exists() {
        eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
        return;
    }
    let shared = Arc::new(Shared::load(&dir).unwrap());
    let lib = Library::new(shared, WorldgenData::new(&dir));
    let mut failed = Vec::new();
    let mut checked = 0;
    for line in REFERENCE.lines().filter(|l| l.starts_with(prefix)) {
        let words: Vec<&str> = line.split(' ').collect();
        let seed: i64 = words[1].parse().unwrap();
        let (scene, origin, config) = case(words[0]);
        let feature = lib.configured_from(&config).unwrap();
        assert!(!matches!(*feature, Feature::Unsupported(_)));
        let mut region = region(&lib, seed, scene);
        let mut random = WorldgenRandom::new(seed);
        let mut ctx = Ctx {
            region: &mut region,
            random: &mut random,
            lib: &lib,
        };
        let placed = feature.place(&mut ctx, origin);
        let got = format!("{placed} {} {}", hash(&region), random.next_long());
        if got != words[2..].join(" ") {
            failed.push(format!("{line} got {got}"));
        }
        checked += 1;
    }
    assert!(checked > 0);
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[test]
fn crevasses_match_the_server() {
    check("crevasse");
}

#[test]
fn templates_match_the_server() {
    check("template:");
}

#[test]
fn fossils_match_the_server() {
    check("fossil:");
}

#[test]
fn sculk_patches_match_the_server() {
    check("sculk:");
}

#[test]
fn corals_and_cave_plants_match_the_server() {
    check("named:");
}
