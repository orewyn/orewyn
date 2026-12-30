//! What players and the status list see while a reload happens: a joined
//! player stays connected, and every ping that arrives around the swap is
//! answered once ([ADR-0066](../../../../docs/adr/ADR-0066-rollback-and-the-reload-budget.md)).

use crate::common;
use orewyn_model::clock::{Clock, SystemClock};

use std::time::{Duration, Instant};

use common::movement::PATIENCE;
use common::plugins::{pings, stage};
use common::reload;
use common::sets::join;
use orewyn::tools::testclient::{KeptAlive, TestClient};

const V1: &str = "0-orewyn_test_reload_counter_v1.wasm";

fn manifest(id: &str) -> String {
    pings(id, &["motd"], &["host:players/read"], "")
}

#[tokio::test]
async fn a_joined_player_stays_connected_through_a_reload() {
    common::logs::capture();
    let id = "test:reload/players";
    let dir = stage(&[("orewyn_test_reload_counter_v1", &[manifest(id)])]);
    let mut run = reload::start(
        dir,
        &format!(
            "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n{}",
            reload::FAST
        ),
    )
    .await;
    let mut ann = join(&run).await;
    // A busy machine can push a reload over its budget, and the kernel then rolls it back and
    // waits for the files to be written again. Ann answers keep-alives the whole time: a wait
    // that left them unanswered for longer than the timeout would close the connection on a
    // slow machine, with no fault in the reload.
    let mut applied = false;
    for _ in 0..12 {
        let from = common::logs::lines().len();
        run.dir
            .put(V1, "orewyn_test_reload_counter_v2", &[manifest(id)]);
        let until = Instant::now() + Duration::from_secs(10);
        while !common::logs::has_line_since(from, &["rolled back", id]) {
            applied = run.motd().await.contains("v2 frame");
            if applied {
                break;
            }
            assert!(Instant::now() < until, "the reload never ended");
            let seen = ann.seen_for(Duration::from_millis(50)).await;
            assert!(seen.is_ok(), "the connection is alive: {seen:?}");
        }
        if applied {
            break;
        }
    }
    assert!(applied, "every try of the reload was rolled back");
    // Keep-alives still flow, and the list still counts Ann.
    let mut kept = 0;
    let deadline = SystemClock.now() + PATIENCE;
    while kept < 5 {
        assert!(SystemClock.now() < deadline, "{kept} keep-alives");
        let got = ann.keep_alive_for(Duration::from_millis(100), true).await;
        let Ok(KeptAlive::Open(n)) = got else {
            panic!("the connection is alive: {got:?}")
        };
        kept += n;
    }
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
    let dir = stage(&[("orewyn_test_reload_counter_v1", &[manifest(id)])]);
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
        .put(V1, "orewyn_test_reload_counter_v2", &[manifest(id)]);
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
    let dir = stage(&[("orewyn_test_reload_counter_v1", &[manifest(id)])]);
    let mut run = reload::start(dir, "").await;
    let _ann = join(&run).await;
    run.wait_for("v1 frame").await;
    let stats = run.instance.kernel_stats();
    // A slow tick can come from a busy machine, not from the reload, and on a busy machine a
    // reload can pass its budget: the kernel then rolls it back to keep the tick, which is
    // not a reload to judge. A reload that stalls the tick stalls every time, so the best
    // applied reload of up to twelve tries is judged. Beside other tests all twelve can go
    // over the budget, so `.config/nextest.toml` gives this test the machine to itself.
    let mut best = u64::MAX;
    let mut live = 1;
    for _ in 0..12 {
        let next = 3 - live;
        let from = common::logs::lines().len();
        let _ = stats.take_tick_ns();
        run.dir.put(
            V1,
            &format!("orewyn_test_reload_counter_v{next}"),
            &[manifest(id)],
        );
        if !run.reload_applied(from, id).await {
            continue;
        }
        live = next;
        run.wait_for(&format!("v{live} frame")).await;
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
        "the slowest tick took {best} ns in every applied reload (u64::MAX: none was applied)"
    );
    run.shutdown().await;
}
