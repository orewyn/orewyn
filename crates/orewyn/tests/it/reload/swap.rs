//! Reloading a plugin while the instance runs: the code changes between two
//! ticks ([ADR-0061](../../../../docs/adr/ADR-0061-the-reload-trigger-and-reload-sets.md)).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{pings, stage};
use common::reload;

fn counter(id: &str) -> String {
    pings(id, &["motd"], &[], "")
}

#[tokio::test]
async fn replacing_the_file_swaps_the_code_and_the_next_ping_shows_it() {
    common::logs::capture();
    let id = "test:reload/swap";
    let dir = stage(&[("orewyn_test_reload_plain_v1", &[counter(id)])]);
    let mut run = reload::start(dir, "").await;
    assert!(run.motd().await.contains("v1 frame 1"));
    run.dir.put(
        "0-orewyn_test_reload_plain_v1.wasm",
        "orewyn_test_reload_plain_v2",
        &[counter(id)],
    );
    run.wait_for("v2 frame").await;
    run.wait_for_log(&["reload applied", id]).await;
    run.shutdown().await;
}
