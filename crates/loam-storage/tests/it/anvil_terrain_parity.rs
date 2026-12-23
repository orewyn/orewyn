//! The terrain parity check: the blocks and biomes that the generator of each dimension gives a
//! chunk at `carvers` against the reference chunks that the vanilla server wrote with empty
//! feature lists (`cargo xtask reference-chunks --set terrain [--dimension nether]`). Without a
//! recording the test says so and passes. Chunks that depend on the load order are skipped and
//! counted. `cargo xtask parity [--dimension <name>] [--full]` runs it in a release build.
#![allow(
    missing_docs,
    clippy::unwrap_used,
    clippy::cast_possible_truncation,
    reason = "a test file"
)]

use crate::parity;

use loam_storage::anvil::WorldFolder;
use loam_vanilla::worldgen::stem::Stem;
use parity::{Case, case, read_json, vanilla_dir};

#[derive(Default)]
struct Tally {
    chunks: usize,
    skipped: usize,
    spread: usize,
    blocks: usize,
    biomes: usize,
}

fn compare(case: &Case, limit: usize) -> Option<Tally> {
    let seeds = std::fs::read_dir(&case.recordings).ok()?;
    let mut tally = Tally::default();
    for seed_dir in seeds.flatten() {
        let manifest = read_json(&seed_dir.path().join("manifest.json"));
        let seed = manifest["seed"].as_i64().unwrap();
        let skip = manifest["order_dependent"].as_array().unwrap();
        let mut regions = WorldFolder::new(seed_dir.path())
            .dimension(case.stem.dimension_type, false)
            .unwrap();
        for target in manifest["targets"].as_array().unwrap().iter().take(limit) {
            if skip.contains(target) {
                tally.skipped += 1;
                continue;
            }
            let x = target[0].as_i64().unwrap() as i32;
            let z = target[1].as_i64().unwrap() as i32;
            let nbt = regions.read_nbt(x, z).unwrap().unwrap();
            let want = case.codec.decode(&nbt).unwrap();
            let got = case.generate(seed, x, z);
            let (blocks, spread) =
                case.block_differences(&want, got.pos, |[x, y, z]| got.block(x, y, z));
            let biomes = case.biome_differences(&want, &got);
            if let Some(&[bx, y, bz]) = blocks.first() {
                eprintln!(
                    "{} seed {seed} chunk ({x}, {z}): {} blocks differ, first at {bx} {y} {bz}: {} (mine) vs {}",
                    case.name,
                    blocks.len(),
                    case.name_of(got.block(bx, y, bz).unwrap()),
                    case.name_of(want.block(bx, y, bz).unwrap()),
                );
            }
            if biomes > 0 {
                eprintln!(
                    "{} seed {seed} chunk ({x}, {z}): {biomes} biome cells differ",
                    case.name
                );
            }
            tally.chunks += 1;
            tally.spread += spread;
            tally.blocks += blocks.len();
            tally.biomes += biomes;
        }
    }
    Some(tally)
}

#[test]
fn terrain_matches_the_reference_chunks() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    // A debug build takes long for every chunk, so `cargo test` compares the first targets of
    // each seed. `LOAM_PARITY_ALL=1` with `--release` compares them all.
    let limit = if std::env::var_os("LOAM_PARITY_ALL").is_some() {
        usize::MAX
    } else {
        6
    };
    let only = std::env::var("LOAM_PARITY_DIMENSION").ok();
    let mut wrong = 0;
    for stem in Stem::ALL {
        let case = case(&dir, stem, "terrain");
        if only.as_deref().is_some_and(|o| o != case.name) {
            continue;
        }
        let Some(t) = compare(&case, limit) else {
            eprintln!(
                "skipped: no {} terrain reference (run `cargo xtask reference-chunks --accept-eula --set terrain --dimension {}`)",
                case.name, case.name
            );
            continue;
        };
        eprintln!(
            "{}: {} chunks compared, {} skipped for load order, {} blocks of block ticks ignored, {} blocks and {} biome cells differ",
            case.name, t.chunks, t.skipped, t.spread, t.blocks, t.biomes
        );
        wrong += t.blocks + t.biomes;
    }
    assert_eq!(wrong, 0);
}
