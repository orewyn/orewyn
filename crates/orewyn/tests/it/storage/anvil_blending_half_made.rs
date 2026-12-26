//! An old chunk that its version left half made: served with its own terrain, still old after
//! it is saved, and with the fluids and leaves at its border ticked.
#![allow(clippy::unwrap_used, reason = "a test file")]

use orewyn::model::world_storage::WorldStorage;
use std::sync::Arc;

use orewyn::storage::anvil::AnvilStorage;
use orewyn::vanilla::worldgen::provider::VanillaGenerator;
use orewyn::vanilla::worldgen::stem::Stem;
use orewyn::wire::{Nbt, NbtCompound};
use orewyn_shared::world::provider::{OldChunks, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockPos, ChunkPos, Preset, Status};

use crate::storage::anvil_storage::overworld;
use crate::storage::parity;

#[test]
fn a_half_made_old_chunk_keeps_its_terrain_and_ticks_its_border() {
    let Some(dir) = parity::vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let case = parity::case(&dir, Stem::OVERWORLD, "terrain");
    let blocks = case.codec.registries.blocks.clone();
    let state = |name| blocks.state_id_or_default(name, &[]).unwrap();
    // Stone up to y = 0, then at the west side water and above it a leaf block.
    let mut chunk = case.empty(0, 0);
    for (x, z, y) in
        (0..16).flat_map(|x| (0..16).flat_map(move |z| (-64..=0).map(move |y| (x, z, y))))
    {
        chunk.set_block(x, y, z, state("minecraft:stone"));
    }
    chunk.set_block(8, -20, 8, state("minecraft:gold_block"));
    chunk.set_block(0, 1, 8, state("minecraft:water"));
    chunk.set_block(0, 2, 8, state("minecraft:oak_leaves"));
    chunk.status = Status::Carvers;
    let mut nbt = case.codec.encode(&chunk).unwrap();
    let data = NbtCompound::new()
        .with("min_section", Nbt::Int(-4))
        .with("max_section", Nbt::Int(20));
    nbt.insert("blending_data", Nbt::Compound(data));

    let folder = tempfile::tempdir().unwrap();
    let storage = Arc::new(AnvilStorage::new(case.codec.clone()));
    let path = folder.path().to_str().unwrap();
    storage.open("orewyn:world", path, &overworld()).unwrap();
    let old = case.codec.decode(&nbt).unwrap();
    storage.save("orewyn:world", &[old]).unwrap();

    let generator =
        VanillaGenerator::new(dir, Arc::new(blocks.clone()), case.codec.registries.biomes);
    let world = WorldCtx {
        world: "orewyn:world".to_owned(),
        seed: 12_345,
        structures: false,
        dimension: "minecraft:overworld".to_owned(),
        preset: Preset::Normal,
    };
    generator.use_storage(&world, Arc::<AnvilStorage>::clone(&storage));
    let at = [ChunkPos { x: 0, z: 0 }];
    let stored = storage
        .load("orewyn:world", &at)
        .unwrap()
        .remove(0)
        .unwrap();
    let made = generator
        .generate(&world, stored, Status::Features, &[])
        .unwrap();

    assert_eq!(made.block(8, -20, 8), Some(state("minecraft:gold_block")));
    let ticked = |ticks: &[orewyn_shared::world::ticks::SavedTick], y, name: &str| {
        let pos = BlockPos { x: 0, y, z: 8 };
        ticks
            .iter()
            .filter(|t| t.pos == pos && t.name == name)
            .count()
    };
    assert_eq!(ticked(&made.ticks.fluids, 1, "minecraft:water"), 1);
    assert_eq!(ticked(&made.ticks.blocks, 2, "minecraft:oak_leaves"), 1);

    storage.save("orewyn:world", &[made]).unwrap();
    let saved = storage.old_chunk("orewyn:world", at[0]).unwrap();
    assert!(saved.is_some(), "still old after its features");
}
