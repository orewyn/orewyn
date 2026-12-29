//! Anvil, Linear, Polar and Slime, each with what its format cannot hold.

use std::sync::Arc;

use orewyn_anvil::{AnvilStorage, ChunkCodec, Registries};
use orewyn_linear::LinearRegion;
use orewyn_model::model::world_storage::WorldStorage;
use orewyn_polar::Polar;
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, Dimension, Formats};
use orewyn_slime::Slime;
use orewyn_storage::WholeWorld;
use orewyn_storage::upgrade::VanillaUpgrade;
use orewyn_storage_conformance::{Part, Subject, check};

const VERSION: i32 = 5141;
const REPORT: &str = r#"{
  "minecraft:air": {"states": [{"id": 0, "default": true}]},
  "minecraft:stone": {"states": [{"id": 1, "default": true}]},
  "minecraft:dirt": {"states": [{"id": 2, "default": true}]}
}"#;

fn blocks() -> BlockRegistry {
    BlockRegistry::from_report(REPORT).unwrap()
}

fn biomes() -> BiomeRegistry {
    BiomeRegistry::new(vec!["minecraft:plains".into(), "minecraft:desert".into()])
}

fn codec() -> ChunkCodec {
    ChunkCodec {
        registries: Registries {
            blocks: blocks(),
            biomes: biomes(),
        },
        dimension: Dimension::OVERWORLD,
        data_version: VERSION,
    }
}

fn formats() -> Formats {
    codec().registries.formats()
}

fn run(path: &str, cannot: &[Part], provider: &dyn Fn() -> Box<dyn WorldStorage>) {
    check(&Subject {
        provider,
        path,
        formats: formats(),
        blocks: [1, 2],
        biomes: [0, 1],
        cannot,
    });
}

#[test]
fn anvil_passes() {
    run("world", &[], &|| Box::new(AnvilStorage::new(codec())));
}

#[test]
fn linear_passes() {
    run("world", &[], &|| {
        Box::new(AnvilStorage::new(codec()).with_region_format(LinearRegion::FORMAT))
    });
}

#[test]
fn polar_passes() {
    let cannot = [
        Part::EdgeLight,
        Part::ScheduledTicks,
        Part::PartialChunks,
        Part::Entities,
        Part::PluginData,
        Part::UnknownData,
        Part::Seed,
    ];
    run("world.polar", &cannot, &|| {
        let upgrade = Arc::new(VanillaUpgrade::new(VERSION));
        let polar = Polar::new(blocks(), biomes(), VERSION, upgrade);
        Box::new(WholeWorld::new(polar))
    });
}

#[test]
fn slime_passes() {
    run("world.slime", &[Part::EdgeLight, Part::Seed], &|| {
        let slime = Slime::new(codec(), Arc::new(VanillaUpgrade::new(VERSION)));
        Box::new(WholeWorld::new(slime))
    });
}
