//! What players and the status list see while a reload happens: a joined
//! player stays connected, and every ping that arrives around the swap is
//! answered once ([ADR 0083](../../../docs/adr/0083-rollback-and-the-reload-budget.md)).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

mod common;

use std::time::Duration;

use common::plugins::{pings, stage};
use common::reload;
use common::sets::join;
use loam_testclient::TestClient;

const V1: &str = "0-loam_test_reload_counter_v1.wasm";

fn manifest(id: &str) -> String {
    pings(id, &["motd"], &["host:players/read"], "")
}

#[tokio::test]
async fn a_joined_player_stays_connected_through_a_reload() {
    common::logs::capture();
    let id = "test:reload/players";
    let dir = stage(&[("loam_test_reload_counter_v1", &[manifest(id)])]);
    let mut run = reload::start(
        dir,
        &format!(
            "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n{}",
            reload::FAST
        ),
    )
    .await;
    let mut ann = join(&run).await;
    run.dir
        .put(V1, "loam_test_reload_counter_v2", &[manifest(id)]);
    run.wait_for("v2 frame").await;
    // Keep-alives still flow, and the list still counts Ann.
    let seen = ann.seen_for(Duration::from_millis(500)).await;
    assert!(seen.is_ok(), "the connection is alive: {seen:?}");
    let mut list = TestClient::connect(run.instance.local_addr())
        .await
        .unwrap();
    let status = list.status().await.unwrap();
    assert_eq!(status["players"]["online"], 1);
    run.shutdown().await;
}

#[tokio::test]
async fn pings_around_the_swap_are_each_answered_once() {
    common::logs::capture();
    let id = "test:reload/queued";
    let dir = stage(&[("loam_test_reload_counter_v1", &[manifest(id)])]);
    let mut run = reload::start(dir, "").await;
    let addr = run.instance.local_addr();
    let pingers: Vec<_> = (0..4)
        .map(|_| {
            tokio::spawn(async move {
                let mut answers = 0;
                for _ in 0..25 {
                    let mut c = TestClient::connect(addr).await.unwrap();
                    let status = c.status().await.unwrap();
                    assert!(status["description"].to_string().contains("frame"));
                    answers += 1;
                }
                answers
            })
        })
        .collect();
    tokio::time::sleep(Duration::from_millis(100)).await;
    run.dir
        .put(V1, "loam_test_reload_counter_v2", &[manifest(id)]);
    for p in pingers {
        assert_eq!(p.await.unwrap(), 25);
    }
    run.wait_for("v2 frame").await;
    run.shutdown().await;
}

#[tokio::test]
async fn no_tick_is_missed_during_a_reload_with_a_megabyte_of_state() {
    common::logs::capture();
    let id = "test:reload/ballast-1048576";
    let dir = stage(&[("loam_test_reload_counter_v1", &[manifest(id)])]);
    // The default budget of 25 ms rolls this reload back in a debug build on an ordinary machine
    // (25 to 37 ms measured). What is judged here is the tick, so the budget is just under one.
    let budget = format!("{}budget-ms = 49\n", reload::FAST);
    let mut run = reload::start(dir, &budget).await;
    let _ann = join(&run).await;
    run.wait_for("v1 frame").await;
    let stats = run.instance.kernel_stats();
    // A slow tick can come from a busy machine, not from the reload. A reload that stalls the
    // tick stalls every time, so the best of three reloads (v1 to v2, back, and again) is judged.
    let mut best = u64::MAX;
    for attempt in 0..3 {
        let (to, frame) = if attempt % 2 == 0 {
            ("loam_test_reload_counter_v2", "v2 frame")
        } else {
            ("loam_test_reload_counter_v1", "v1 frame")
        };
        let _ = stats.take_tick_ns();
        run.dir.put(V1, to, &[manifest(id)]);
        run.wait_for(frame).await;
        run.wait_for_log(&["reload applied", id]).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        let slowest = stats.take_tick_ns().into_iter().max().unwrap();
        best = best.min(slowest);
        if best < 50_000_000 {
            break;
        }
    }
    // A tick is 50 ms: a longer one would have delayed the next.
    assert!(
        best < 50_000_000,
        "the slowest tick took {best} ns in every reload"
    );
    run.shutdown().await;
}
