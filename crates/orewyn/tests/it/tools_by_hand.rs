//! Tools and hands with no plugin: what an item does to a block that nobody claims is nothing.

use crate::common;

use common::building::{
    HOTBAR, assert_blocks, item, joined, passes, seen_until_ack, start_still, state_of,
};
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

/// The block beside the player, on the floor.
const AT: [i32; 3] = [2, 63, 0];

#[tokio::test]
async fn an_unclaimed_item_changes_no_block_that_it_is_used_on() {
    let instance = start_still("creative").await;
    let mut ann = joined(&instance, "Ann").await;
    let cases = [
        ("iron_axe", "oak_log[axis=x]"),
        ("iron_hoe", "dirt"),
        ("iron_hoe", "rooted_dirt"),
        ("iron_shovel", "grass_block"),
        ("iron_shovel", "campfire[lit=true]"),
        ("pumpkin_pie", "composter[level=3]"),
        ("stick", "light[level=15]"),
    ];
    for (sequence, (held, block)) in (1..).zip(cases) {
        instance.command(&format!("setblock 2 63 0 {block}"));
        passes(&mut ann, AT, block).await;
        ann.set_creative_slot(HOTBAR, item(held)).await.unwrap();
        ann.use_item_on(AT, BlockFace::Up, sequence).await.unwrap();
        seen_until_ack(&mut ann, sequence).await;
        assert_blocks(&ann, &[(AT, state_of(block))]);
    }
    instance.shutdown().await;
}
