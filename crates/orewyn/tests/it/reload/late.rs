//! A kernel that answers a reload late: the next set still compares against what runs
//! ([ADR-0061](../../../../docs/adr/ADR-0061-the-reload-trigger-and-reload-sets.md)).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{pings, stage};
use common::reload;

#[tokio::test]
async fn a_plugin_added_by_a_late_reload_is_removed_by_the_next_one() {
    common::logs::capture();
    let mut run = reload::start(stage(&[]), "").await;
    let stats = run.instance.kernel_stats();
    let id = "test:reload/late";

    // A held tick loop applies no reload set, like a stalled tick thread.
    stats.pace().hold_at_multiple(1);
    run.dir.put(
        "9-late.wasm",
        "orewyn_test_reload_counter_v1",
        &[pings(id, &["motd"], &[], "")],
    );
    run.save_config();
    run.wait_for_log(&["the kernel has not answered a reload"])
        .await;
    stats.pace().release();
    run.wait_for("v1 frame 1").await;

    run.dir.delete("9-late.wasm");
    run.wait_for("An orewyn server").await;
    run.shutdown().await;
}
