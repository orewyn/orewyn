//! Big dripleaves, as a second player sees one give way under the first.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::tools::testclient::TestClient;

use crate::common::building::{joined, passes, start, world};

/// On the ground, a step from where players join.
const LEAF: [i32; 3] = [3, 63, 0];

/// Waits until the leaf shows `tilt`, however briefly it does.
async fn tilts(client: &mut TestClient, tilt: &str) {
    passes(client, LEAF, &format!("big_dripleaf[tilt={tilt}]")).await;
}

#[tokio::test]
async fn others_see_a_big_dripleaf_give_way_under_a_player() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command("setblock 3 62 0 clay");
    instance.command("setblock 3 63 0 big_dripleaf");
    tilts(&mut bob, "none").await;

    ann.move_to(3.5, 63.9375, 0.5).await.unwrap();
    tilts(&mut bob, "partial").await;
    tilts(&mut bob, "full").await;

    // The client of a player falls through; then the leaf comes back up.
    ann.move_to(3.5, 63.0, 0.5).await.unwrap();
    tilts(&mut bob, "none").await;
    instance.shutdown().await;
}
