//! `setblock` and `fill`: a client sees the blocks that they change (milestone 0.2.4).

mod place;

use crate::common;
use orewyn::tools::testclient::TestClient;

use crate::common::scene::start;
use common::answers::{until_client, up_to_now};
use common::building::{assert_blocks, joined, state, world};
use common::worlds::stays;

#[tokio::test]
async fn setblock_and_fill_change_what_a_client_sees() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 2 63 0 stone");
    instance.command("fill 4 63 4 6 65 6 stone hollow");
    instance.command("fill 4 63 4 6 63 6 dirt replace stone");
    // Over the limit: nothing changes.
    instance.command("fill 0 63 8 40 100 40 stone");
    up_to_now(&instance, &mut ann).await;
    let built = [
        ([2, 63, 0], "stone"),
        ([4, 63, 4], "dirt"),
        ([5, 65, 5], "stone"),
        ([5, 64, 5], "air"),
        ([0, 63, 8], "air"),
    ];
    let shows = |c: &TestClient| {
        let is = |&([x, y, z], name): &([i32; 3], &str)| c.block_at(x, y, z) == state(name);
        built.iter().all(is)
    };
    until_client(&mut ann, shows).await;
    let untouched = |c: &TestClient| c.block_at(0, 63, 8) == state("air");
    stays(&mut ann, 600, untouched).await;
    assert_blocks(&ann, &built.map(|(at, name)| (at, state(name))));
    instance.shutdown().await;
}
