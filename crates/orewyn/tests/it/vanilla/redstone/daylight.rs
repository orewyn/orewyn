//! A player sees a daylight detector follow the sun, and inverts it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{assert_blocks, joined, start, state_of, world};
use common::worlds::seen;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

const DETECTOR: [i32; 3] = [1, 63, 2];

/// Waits until the client sees `want` at the detector, for at most five seconds.
async fn becomes(client: &mut TestClient, want: &str) {
    let [x, y, z] = DETECTOR;
    for _ in 0..50 {
        if client.block_at(x, y, z) == state_of(want) {
            break;
        }
        seen(client, 100).await;
    }
    assert_blocks(client, &[(DETECTOR, state_of(want))]);
}

#[tokio::test]
async fn a_daylight_detector_follows_the_sun_and_a_click_inverts_it() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("time set 6000");
    instance.command("setblock 1 63 2 daylight_detector");
    becomes(&mut ann, "daylight_detector[power=15]").await;

    ann.use_item_on(DETECTOR, BlockFace::Up, 1).await.unwrap();
    becomes(&mut ann, "daylight_detector[inverted=true]").await;

    instance.command("time set 18000");
    becomes(&mut ann, "daylight_detector[inverted=true,power=11]").await;
    instance.shutdown().await;
}
