//! Light follows the blocks that a player places and breaks (milestone 0.2.1).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::building::{dig, joined, place, start, world};
use common::worlds::seen;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;

/// Reads until the light at `at` is `want`.
async fn lit(client: &mut TestClient, sky: bool, at: [i32; 3], want: u8) {
    let [x, y, z] = at;
    for _ in 0..150 {
        if client.light_at(sky, x, y, z) == Some(want) {
            return;
        }
        seen(client, 200).await;
    }
    let got = client.light_at(sky, x, y, z);
    panic!("light at {at:?} stayed {got:?}, not {want}");
}

#[tokio::test]
async fn light_follows_the_blocks() {
    let extra = world("creative", 0.5, None) + "lighting = \"vanilla:lighting\"\n";
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    lit(&mut ann, true, [4, 63, 0], 15).await;
    lit(&mut ann, false, [2, 63, 0], 0).await;

    place(&mut ann, "torch", [2, 62, 0], 1).await;
    lit(&mut ann, false, [2, 63, 0], 14).await;
    // Into the next chunk.
    lit(&mut ann, false, [-1, 63, 0], 11).await;
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [2, 63, 0], 2).await;
    lit(&mut ann, false, [2, 63, 0], 0).await;

    // A block takes the sky light of its cell, and a hole lets it in.
    place(&mut ann, "stone", [4, 62, 0], 3).await;
    lit(&mut ann, true, [4, 63, 0], 0).await;
    lit(&mut ann, true, [6, 62, 0], 0).await;
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [6, 62, 0], 4).await;
    lit(&mut ann, true, [6, 62, 0], 15).await;
    instance.shutdown().await;
}

/// The chunk packet leaves out the open sky above the ground, which a client reads as fully
/// lit. A block up there darkens its cell for the client, and breaking it lights the cell again.
#[tokio::test]
async fn light_follows_a_block_in_the_open_sky() {
    let extra = world("creative", 0.5, None) + "lighting = \"vanilla:lighting\"\n";
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // y = 64 is the first block of a chunk section that holds only air.
    lit(&mut ann, true, [3, 64, 2], 15).await;

    place(&mut ann, "stone", [3, 62, 2], 1).await;
    place(&mut ann, "stone", [3, 63, 2], 2).await;
    lit(&mut ann, true, [3, 64, 2], 0).await;
    lit(&mut ann, true, [4, 64, 2], 15).await;
    lit(&mut ann, true, [3, 80, 2], 15).await;

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [3, 64, 2], 3).await;
    lit(&mut ann, true, [3, 64, 2], 15).await;
    instance.shutdown().await;
}
