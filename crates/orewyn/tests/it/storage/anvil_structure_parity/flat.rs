//! The same check for the recorded flat world.

use std::sync::Arc;

use orewyn::vanilla::worldgen::structure::Catalog;

use super::{DIMENSIONS, Totals, compare, vanilla_dir};
use crate::storage::common::recordings;

/// Vanilla's flat world starts only its own structure sets, on the heights of its layers.
#[test]
fn flat_world_structures_match_the_reference_chunks() {
    let Some(dir) = vanilla_dir() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let Ok(seeds) = std::fs::read_dir(dir.join("reference/preset_flat/structures")) else {
        recordings::skip(
            "no flat structures reference (run `cargo xtask reference-chunks --accept-eula --set structures --preset flat`)",
        );
        return;
    };
    let catalog = Arc::new(Catalog::load(&dir).unwrap());
    let mut totals = Totals::default();
    for seed_dir in seeds.flatten() {
        compare(
            (&dir, &catalog),
            DIMENSIONS[0],
            &seed_dir.path(),
            &mut totals,
        );
    }
    assert!(totals.referenced > 0, "the recording holds no structure");
    assert_eq!(totals.wrong, Vec::<String>::new());
}
