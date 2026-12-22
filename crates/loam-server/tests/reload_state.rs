//! State across a reload, rollback, and the restore after a trap
//! ([ADR 0077](../../../docs/adr/0077-the-lifecycle-contract-and-state-entries.md),
//! [ADR 0079](../../../docs/adr/0079-periodic-saves-for-trap-recovery.md),
//! [ADR 0083](../../../docs/adr/0083-rollback-and-the-reload-budget.md)).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

mod common;

use std::time::Duration;

use common::plugins::{pings, stage};
use common::reload::{self, Running};

const V1: &str = "0-loam_test_reload_counter_v1.wasm";

fn manifest(id: &str) -> String {
    pings(id, &["motd"], &[], "")
}

async fn counter(id: &str, extra: &str) -> Running {
    common::logs::capture();
    let dir = stage(&[("loam_test_reload_counter_v1", &[manifest(id)])]);
    reload::start(dir, extra).await
}

async fn pings_of(run: &Running, n: usize) {
    for _ in 0..n {
        run.motd().await;
    }
}

#[tokio::test]
async fn state_carries_over_a_reload() {
    let id = "test:reload/carry";
    let mut run = counter(id, "").await;
    pings_of(&run, 3).await;
    run.dir
        .put(V1, "loam_test_reload_counter_v2", &[manifest(id)]);
    // The pings of the wait also count, so a slow reload shows a higher frame. The first
    // answer of the new copy goes on from the old count: without the state it would be 1.
    let first = run.wait_for("v2 frame").await;
    let digits: String = first
        .split("frame ")
        .nth(1)
        .unwrap()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let frame: u32 = digits.parse().unwrap();
    assert!(frame >= 4, "{first}");
    run.shutdown().await;
}

#[tokio::test]
async fn a_plugin_without_state_hooks_starts_again_and_the_log_says_so() {
    common::logs::capture();
    let id = "test:reload/plain";
    let dir = stage(&[("loam_test_reload_plain_v1", &[manifest(id)])]);
    let mut run = reload::start(dir, "").await;
    pings_of(&run, 3).await;
    assert!(run.motd().await.contains("v1 frame 4"));
    run.dir.put(
        "0-loam_test_reload_plain_v1.wasm",
        "loam_test_reload_plain_v2",
        &[manifest(id)],
    );
    run.wait_for("v2 frame 1").await;
    assert!(common::logs::has_line(&[id, "no state hooks"]));
    run.shutdown().await;
}

async fn refused_restore(mode: &str, reason: &str) {
    let count = 5;
    let id = format!("test:reload/{mode}");
    let mut run = counter(&id, "").await;
    pings_of(&run, count).await;
    run.dir
        .put(V1, "loam_test_reload_counter_v2", &[manifest(&id)]);
    run.wait_for_log(&["rolled back", &id, reason]).await;
    // The old copy is still live, with its memory.
    assert!(
        run.motd()
            .await
            .contains(&format!("v1 frame {}", count + 1))
    );
    run.shutdown().await;
}

#[tokio::test]
async fn a_restore_that_returns_an_error_rolls_the_reload_back() {
    refused_restore("restore-error", "restore refuses the state").await;
}

#[tokio::test]
async fn a_restore_that_traps_rolls_the_reload_back() {
    refused_restore("restore-trap", "trap").await;
}

#[tokio::test]
async fn a_restore_that_never_returns_hits_the_hard_deadline_and_rolls_back() {
    refused_restore("restore-hang", "deadline").await;
}

#[tokio::test]
async fn a_reload_over_the_budget_rolls_back_and_names_the_slowest_step() {
    let id = "test:reload/restore-slow";
    let mut run = counter(
        id,
        "[plugin-reload]\npoll-ms = 25\ndebounce-ms = 25\nbudget-ms = 1\n",
    )
    .await;
    pings_of(&run, 5).await;
    run.dir
        .put(V1, "loam_test_reload_counter_v2", &[manifest(id)]);
    run.wait_for_log(&["rolled back", "over the budget", "slowest step", id])
        .await;
    assert!(run.motd().await.contains("v1 frame 6"));
    run.shutdown().await;
}

/// Waits until the kernel is `phase` ticks past a multiple of 20.
async fn wait_for_phase(run: &Running, phase: u64) {
    while run.instance.kernel_stats().ticks() % 20 != phase {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[tokio::test]
async fn after_a_trap_the_new_copy_restores_the_last_periodic_save() {
    let id = "test:reload/trapper";
    let run = counter(
        id,
        "[plugin-reload]\npoll-ms = 25\ndebounce-ms = 25\nsave-interval-ticks = 20\n",
    )
    .await;
    wait_for_phase(&run, 5).await;
    pings_of(&run, 4).await;
    // The next save, a second later, holds the count 4.
    tokio::time::sleep(Duration::from_millis(100)).await;
    wait_for_phase(&run, 5).await;
    run.motd().await; // ping 5
    run.motd().await; // ping 6 traps: the status shows the default
    let after = run.motd().await;
    assert!(
        after.contains("v1 frame 5"),
        "the copy restored the save of 4, not the memory of 5 and not nothing: {after}"
    );
    run.shutdown().await;
}

#[tokio::test]
async fn a_restore_that_traps_counts_toward_the_disable_limit() {
    let id = "test:reload/poison";
    let run = counter(
        id,
        "[plugin-reload]\npoll-ms = 25\ndebounce-ms = 25\nsave-interval-ticks = 2\n[plugin-limits]\ntraps-before-disable = 2\n",
    )
    .await;
    pings_of(&run, 5).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    run.motd().await; // ping 6 traps; the restore of the save of 5 traps too
    tokio::time::sleep(Duration::from_millis(200)).await;
    let off = run.instance.kernel_stats().disabled_plugins();
    assert!(off.iter().any(|(p, _)| p == id), "{off:?}");
    run.shutdown().await;
}

#[tokio::test]
async fn a_scope_that_the_plugin_cannot_run_at_is_refused_and_it_keeps_running() {
    common::logs::capture();
    let id = "test:reload/rescope";
    let safe = "[scaling]\nsafe = [\"world\"]\n";
    let dir = stage(&[(
        "loam_test_reload_counter_v1",
        &[pings(id, &["motd"], &[], safe)],
    )]);
    let extra = format!("{}{}", common::worlds::TWO_WORLDS, reload::FAST);
    let mut run = reload::start(dir, &extra).await;
    pings_of(&run, 2).await;
    run.dir = run.dir.set(id, common::worlds::WORLD_SCOPE);
    run.save_config();
    run.wait_for_log(&["reload refused", id, "an event that has no world"])
        .await;
    run.wait_for("v1 frame").await;
    run.shutdown().await;
}
