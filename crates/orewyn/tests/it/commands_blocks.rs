//! `setblock` and `fill`: a client sees the blocks that they change (milestone 0.2.4).

mod place;

use crate::common;

use common::building::{assert_blocks, joined, start, state, world};
use common::worlds::seen;

#[tokio::test]
async fn setblock_and_fill_change_what_a_client_sees() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 2 63 0 stone");
    instance.command("fill 4 63 4 6 65 6 stone hollow");
    instance.command("fill 4 63 4 6 63 6 dirt replace stone");
    // Over the limit: nothing changes.
    instance.command("fill 0 63 8 40 100 40 stone");
    seen(&mut ann, 1200).await;
    let built = [
        ([2, 63, 0], state("stone")),
        ([4, 63, 4], state("dirt")),
        ([5, 65, 5], state("stone")),
        ([5, 64, 5], state("air")),
        ([0, 63, 8], state("air")),
    ];
    assert_blocks(&ann, &built);
    instance.shutdown().await;
}
