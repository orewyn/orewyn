//! What a hand gets from a beehive: what a client sees.

use crate::common;

use common::building::{
    HOTBAR, assert_blocks, inventory, item, joined, passes, seen_until_ack, start, state_of, world,
};
use common::worlds::{seen_until, stays};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Seen, TestClient};

/// The block beside the player, on the floor.
const AT: [i32; 3] = [2, 63, 0];

async fn with_block(mode: &str, block: &str) -> (Instance, TestClient) {
    let instance = start(&world(mode, 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command(&format!("setblock 2 63 0 {block}"));
    passes(&mut ann, AT, block).await;
    (instance, ann)
}

#[tokio::test]
async fn shears_leave_a_full_beehive_full_without_a_plugin() {
    let (instance, mut ann) = with_block("creative", "beehive[honey_level=5]").await;
    ann.set_creative_slot(HOTBAR, item("shears")).await.unwrap();
    ann.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    seen_until_ack(&mut ann, 1).await;
    let full = state_of("beehive[facing=north,honey_level=5]");
    stays(&mut ann, 1_500, |c| c.block_at(AT[0], AT[1], AT[2]) == full).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn pouring_powder_snow_leaves_the_empty_bucket() {
    let (instance, mut ann) = with_block("creative", "stone").await;
    ann.set_creative_slot(HOTBAR, item("powder_snow_bucket"))
        .await
        .unwrap();
    // The answer comes once the instance has taken the slot.
    ann.request_statistics().await.unwrap();
    let answered = |s: &Seen| matches!(s, Seen::Statistics(_));
    seen_until(&mut ann, |_, got| got.iter().any(answered)).await;
    instance.command("gamemode survival Ann");
    let survival = |s: &Seen| matches!(s, Seen::GameMode(0));
    seen_until(&mut ann, |_, got| got.iter().any(survival)).await;
    ann.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    let above = [AT[0], AT[1] + 1, AT[2]];
    let snow = state_of("powder_snow");
    let bucket = item("bucket");
    let got = seen_until(&mut ann, |c, got| {
        let held = inventory(got).and_then(|s| s.at(36)).map(|s| s.item);
        held == Some(bucket) && c.block_at(above[0], above[1], above[2]) == snow
    })
    .await;
    let held = inventory(&got).and_then(|s| s.at(36)).map(|s| s.item);
    assert_eq!(held, Some(bucket), "{got:?}");
    assert_blocks(&ann, &[(above, snow)]);
    instance.shutdown().await;
}
