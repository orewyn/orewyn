//! Every placed feature of the game's data parses, so a new type or provider cannot stay
//! unnoticed until a chunk reaches it.

use std::path::Path;
use std::sync::Arc;

use crate::vanilla::worldgen::data::WorldgenData;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::region::Shared;

/// Feature types not built yet: the trees, which another track builds, and the types that only
/// the Nether, the void and villages use (milestone 0.1.2 and later).
const PENDING: [&str; 10] = [
    "block_pile",
    "delta_feature",
    "fallen_tree",
    "huge_fungus",
    "netherrack_replace_blobs",
    "random_neighbor_spread",
    "single_block_pillar",
    "stepped_column_cluster",
    "tree",
    "void_start_platform",
];

#[test]
fn every_placed_feature_parses() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.exists() {
        eprintln!("data/vanilla/26.4.1 is missing: run `cargo xtask extract-data`");
        return;
    }
    let shared = Arc::new(
        Shared::load(&dir, &orewyn_datapack::Content::vanilla(&dir).unwrap().tags).unwrap(),
    );
    let lib = Library::new(shared, WorldgenData::new(&dir));
    let root = dir.join("data/minecraft/worldgen/placed_feature");
    let mut failed = Vec::new();
    let mut folders = vec![root.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let name = path.strip_prefix(&root).unwrap().with_extension("");
            let name = format!("minecraft:{}", name.to_str().unwrap());
            if let Err(e) = lib.placed(&name) {
                failed.push(format!("{name}: {e}"));
            }
        }
    }
    failed.sort();
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    let unsupported = lib.unsupported.lock().unwrap();
    let unknown: Vec<_> = unsupported
        .iter()
        .filter(|t| !PENDING.contains(&t.as_str()))
        .collect();
    assert!(unknown.is_empty(), "not supported: {unknown:?}");
}
