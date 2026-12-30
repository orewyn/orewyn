//! A conversion to Polar, which holds no entities, says which chunks lose some.

use std::sync::Arc;

use orewyn::model::world_storage::WorldStorage;
use orewyn::model::world_upgrade::WorldUpgrader;
use orewyn::storage::anvil::{AnvilStorage, ENTITIES_KEY};
use orewyn::storage::{Polar, WholeWorld, convert};
use orewyn_model::wire::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::{Chunk, Preset, SectionLight};

use crate::storage::anvil_helpers::{VERSION, codec, overworld, stone_chunk};

const WORLD: &str = "orewyn:world";

/// Nothing here is old, so nothing is upgraded.
struct NoUpgrade;

impl WorldUpgrader for NoUpgrade {
    fn upgrade(&self, kind: &str, _: i32, _: &[u8]) -> Result<Vec<u8>, String> {
        Err(format!("unexpected upgrade of a {kind}"))
    }
}

/// A chunk whose only entity is one `id`.
fn with_entity(id: &str) -> Chunk {
    let codec = codec(VERSION);
    let mut chunk = stone_chunk(&codec, 0, 0);
    // A chunk with no light is read as one that still has to be lit, not as a finished one.
    chunk.light.make_mut().sky.fill(SectionLight::Uniform(15));
    chunk.light.make_mut().block.fill(SectionLight::Uniform(0));
    let mut nbt = codec.encode(&chunk).unwrap();
    let pos = [0.5, -63.0, 0.5].map(Nbt::Double).to_vec();
    let stone = NbtCompound::new().with("Name", Nbt::String("minecraft:stone".into()));
    let entity = NbtCompound::new()
        .with("id", Nbt::String(id.into()))
        .with("Pos", Nbt::List(NbtList::new(pos).unwrap()))
        .with("BlockState", Nbt::Compound(stone));
    let entities = NbtList::new(vec![Nbt::Compound(entity)]).unwrap();
    nbt.insert(ENTITIES_KEY, Nbt::List(entities));
    codec.decode(&nbt).unwrap()
}

#[test]
fn a_conversion_to_polar_reports_boats_minecarts_and_falling_blocks() {
    for id in ["oak_boat", "minecart", "falling_block"] {
        let chunk = with_entity(&format!("minecraft:{id}"));
        // The entity is in its own list, not among the unknown data.
        let lists = [
            chunk.boats.as_ref().map(Vec::len),
            chunk.minecarts.as_ref().map(Vec::len),
            chunk.falling.as_ref().map(Vec::len),
        ];
        assert_eq!(lists.into_iter().flatten().sum::<usize>(), 1, "{id}");

        let dir = tempfile::tempdir().unwrap();
        let source = AnvilStorage::new(codec(VERSION));
        let from = dir.path().join("anvil");
        source
            .open(WORLD, from.to_str().unwrap(), &overworld())
            .unwrap();
        source.save(WORLD, &[chunk]).unwrap();
        let registries = codec(VERSION).registries;
        let polar = Polar::new(
            registries.blocks,
            registries.biomes,
            VERSION,
            Arc::new(NoUpgrade),
        );
        let target = WholeWorld::new(polar);
        let to = dir.path().join("world.polar");
        target
            .open(WORLD, to.to_str().unwrap(), &overworld())
            .unwrap();
        target.world_ready(WORLD, 7, None, &Preset::Normal).unwrap();

        let report = convert(&source, &target, WORLD, |_| {}).unwrap();

        assert_eq!(report.written, 1, "{id}");
        assert_eq!(report.lost.get("entities"), Some(&1), "{id}");
    }
}
