//! The claims of a vanilla save's points of interest stay through a save of Orewyn, and end
//! with their block.

use std::path::Path;

use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::poi::{PoiChunk, PoiRecord};

use crate::common::building::{joined, world};
use crate::common::scene;
use crate::common::worlds::seen;

const BED: [i32; 3] = [3, 63, 5];
const OVERWORLD: &str = "minecraft:overworld";

/// The record of the bed, and the chunk that holds it.
fn stored(path: &Path) -> (PoiChunk, PoiRecord) {
    let regions = WorldFolder::new(path).poi(OVERWORLD, false).unwrap();
    let nbt = regions.read_nbt(0, 0).unwrap().unwrap();
    let chunk = PoiChunk::decode(&nbt, "a test").unwrap();
    let record = chunk.sections[&3].records().next().unwrap().clone();
    (chunk, record)
}

/// Sets the blocks on an instance of the world, and saves it.
async fn play(path: &Path, blocks: &[([i32; 3], &str)]) {
    let instance = scene::start(&world("creative", 0.5, Some(path)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for &(at, block) in blocks {
        scene::block(&instance, at, block);
        seen(&mut ann, 500).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claim_stays_until_its_block_goes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    let bed = (BED, "red_bed[part=head] strict");
    play(path, &[bed]).await;
    let (mut chunk, record) = stored(path);
    assert_eq!(
        (record.kind.as_str(), record.free_tickets),
        ("minecraft:home", 1)
    );

    // A villager of vanilla claims the bed.
    let mut claimed = record.clone();
    claimed.free_tickets = 0;
    chunk.sections.get_mut(&3).unwrap().insert(claimed);
    let mut regions = WorldFolder::new(path).poi(OVERWORLD, true).unwrap();
    chunk.save(&mut regions, 0, 0, 0).unwrap();
    drop(regions);

    play(path, &[([4, 63, 5], "stone")]).await;
    assert_eq!(stored(path).1.free_tickets, 0);

    play(path, &[(BED, "air strict"), bed]).await;
    assert_eq!(stored(path).1.free_tickets, 1);
}
