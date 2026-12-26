//! Trees that reach across chunk borders are whole in served chunks.

use std::collections::BTreeMap;
use std::path::Path;

use orewyn_shared::world::Status;
use orewyn_shared::world::provider::{WorldCtx, WorldGenerator};

use super::super::{empty, setup};
use crate::vanilla::worldgen::features::FeatureWorld;

/// Chunks along each side of the area, in a forest.
const SIDE: i32 = 6;
const LOW: (i32, i32) = (3, -5);

#[test]
// complexity: 24, from before the limit (#1446)
fn no_leaf_of_a_served_area_has_lost_its_tree() {
    let Some((g, blocks, biomes)) = setup() else {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    let names = FeatureWorld::new(&dir, 12345).unwrap();
    let world = WorldCtx {
        world: "minecraft:overworld".into(),
        seed: 12345,
        structures: false,
        dimension: "minecraft:overworld".to_owned(),
        preset: orewyn_shared::world::Preset::Normal,
    };
    let mut area = BTreeMap::new();
    for cx in LOW.0..LOW.0 + SIDE {
        for cz in LOW.1..LOW.1 + SIDE {
            let chunk = g
                .generate(
                    &world,
                    empty(&blocks, &biomes, cx, cz),
                    Status::Features,
                    &[],
                )
                .unwrap();
            for y in 60..160 {
                for i in 0..256 {
                    let (x, z) = (cx * 16 + i % 16, cz * 16 + i / 16);
                    let state = chunk.block(x, y, z).unwrap();
                    let registry = names.registry();
                    let name = registry.name(state);
                    // Steps to the trunk: 0 for a log, the `distance` of a leaf.
                    let distance = if name.ends_with("_log") || name.ends_with("_wood") {
                        Some(0)
                    } else if name.ends_with("_leaves") {
                        registry
                            .get(state, "distance")
                            .and_then(|d| d.parse::<u8>().ok())
                    } else {
                        None
                    };
                    let persistent = registry.get(state, "persistent") == Some("true");
                    area.insert((x, y, z), (distance, persistent));
                }
            }
        }
    }
    let mut leaves = 0;
    let mut lost = Vec::new();
    for (&(x, y, z), &(distance, persistent)) in &area {
        let Some(d @ 1..) = distance else {
            continue;
        };
        let around = [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ]
        .map(|(dx, dy, dz)| area.get(&(x + dx, y + dy, z + dz)));
        // At the edge of the area the tree can be outside it.
        if persistent || around.contains(&None) {
            continue;
        }
        leaves += 1;
        if !around
            .iter()
            .flatten()
            .any(|(n, _)| n.is_some_and(|n| n < d))
        {
            lost.push((x, y, z));
        }
    }
    eprintln!("{leaves} leaves, {} with no way to a trunk", lost.len());
    assert!(leaves > 500, "{leaves}");
    // A few stay in one world decorated in order too (0.1% here). A served world that cuts
    // trees at chunk borders had 1%.
    assert!(
        lost.len() * 500 < leaves,
        "{} of {leaves} leaves with no way to a trunk, such as {:?}",
        lost.len(),
        &lost[..lost.len().min(8)]
    );
}
