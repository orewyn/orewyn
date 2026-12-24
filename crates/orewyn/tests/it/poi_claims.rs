//! The claims of a vanilla save's points of interest stay through a save of orewyn, and end
//! with their block.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;

use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::poi::{PoiChunk, PoiRecord};

use crate::common::building::{joined, start, world};
use crate::common::worlds::seen;

const BED: &str = "3 63 5";
const OVERWORLD: &str = "minecraft:overworld";

/// The record of the bed, and the chunk that holds it.
fn stored(path: &Path) -> (PoiChunk, PoiRecord) {
    let mut regions = WorldFolder::new(path).poi(OVERWORLD, false).unwrap();
    let nbt = regions.read_nbt(0, 0).unwrap().unwrap();
    let chunk = PoiChunk::decode(&nbt, "a test").unwrap();
    let record = chunk.sections[&3].records().next().unwrap().clone();
    (chunk, record)
}

/// Runs the commands on an instance of the world, and saves it.
async fn play(path: &Path, commands: &[&str]) {
    let instance = start(&world("creative", 0.5, Some(path)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for command in commands {
        instance.command(command);
        seen(&mut ann, 500).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claim_stays_until_its_block_goes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    let bed = format!("setblock {BED} red_bed[part=head] strict");
    play(path, &[&bed]).await;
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

    play(path, &["setblock 4 63 5 stone"]).await;
    assert_eq!(stored(path).1.free_tickets, 0);

    let air = format!("setblock {BED} air strict");
    play(path, &[&air, &bed]).await;
    assert_eq!(stored(path).1.free_tickets, 1);
}
