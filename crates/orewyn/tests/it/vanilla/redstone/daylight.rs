//! A player sees a daylight detector follow the sun, and inverts it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{joined, settles, start, world};
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

const DETECTOR: [i32; 3] = [1, 63, 2];

#[tokio::test]
async fn a_daylight_detector_follows_the_sun_and_a_click_inverts_it() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("time set 6000");
    instance.command("setblock 1 63 2 daylight_detector");
    settles(&mut ann, DETECTOR, "daylight_detector[power=15]").await;

    ann.use_item_on(DETECTOR, BlockFace::Up, 1).await.unwrap();
    settles(&mut ann, DETECTOR, "daylight_detector[inverted=true]").await;

    instance.command("time set 18000");
    settles(
        &mut ann,
        DETECTOR,
        "daylight_detector[inverted=true,power=11]",
    )
    .await;
    instance.shutdown().await;
}
