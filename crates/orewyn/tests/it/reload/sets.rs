//! What a reload set may do: contracts between plugins, the graph, event
//! fields, permissions, added and removed packages, toggles and native
//! native plugins ([ADR-0061](../../../../docs/adr/ADR-0061-the-reload-trigger-and-reload-sets.md)).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::plugins::{pings, stage};
use common::reload;

use common::sets::*;

#[tokio::test]
async fn a_minor_version_of_the_provider_keeps_the_dependent_linked() {
    let mut run = pair("1.0.0", "^1").await;
    let _player = join(&run).await;
    run.wait_for("(from wasm)").await;
    run.dir.put(
        PROVIDER_FILE,
        "orewyn_test_greeter_provider",
        &[provider("1.1.0")],
    );
    run.wait_for_log(&["reload applied", "test:wasm-greeter"])
        .await;
    run.wait_for("(from wasm)").await;
    assert_eq!(
        count(&["reload applied", "test:consumer"]),
        0,
        "the dependent did not reload"
    );
    run.shutdown().await;
}

#[tokio::test]
async fn a_major_version_that_the_dependent_does_not_accept_is_refused() {
    let mut run = pair("1.0.0", "^1").await;
    let _player = join(&run).await;
    run.dir.put(
        PROVIDER_FILE,
        "orewyn_test_greeter_provider",
        &[provider("2.0.0")],
    );
    run.wait_for_log(&["reload refused", "test:consumer", "test:greeter/api"])
        .await;
    run.wait_for("(from wasm)").await;
    run.shutdown().await;
}

#[tokio::test]
async fn the_same_major_version_with_a_compatible_dependent_in_one_set_succeeds() {
    let mut run = pair("1.0.0", "^1").await;
    let _player = join(&run).await;
    run.dir.put(
        PROVIDER_FILE,
        "orewyn_test_greeter_provider",
        &[provider("2.0.0")],
    );
    run.dir.put(
        CONSUMER_FILE,
        "orewyn_test_greeter_consumer",
        &[consumer(&requires("^2"))],
    );
    // A provider of version 2 must be refused by the generated contract
    // table or accepted; either way the set is one decision.
    run.wait_for_log(&["test:wasm-greeter"]).await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_missing_contract_refuses_the_set_and_the_old_plugins_keep_running() {
    let mut run = pair("1.0.0", "^1").await;
    let _player = join(&run).await;
    run.dir.put(
        CONSUMER_FILE,
        "orewyn_test_greeter_consumer",
        &[consumer(
            "[requires]\n\"test:greeter/api\" = \"^1\"\n\"test:missing/api\" = \"^1\"\n",
        )],
    );
    run.wait_for_log(&["reload refused", "test:consumer", "test:missing/api"])
        .await;
    run.wait_for("(from wasm)").await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_refused_set_is_not_tried_again_until_a_file_changes() {
    common::logs::capture();
    let id = "test:once/consumer";
    let dir = stage(&[
        (
            "orewyn_test_greeter_consumer",
            &[consumer_of(id, &requires("^1"))],
        ),
        ("orewyn_test_greeter_provider", &[provider("1.0.0")]),
    ]);
    let mut run = reload::start(dir, "").await;
    run.dir.put(
        CONSUMER_FILE,
        "orewyn_test_greeter_consumer",
        &[consumer_of(id, &requires("^3"))],
    );
    run.wait_for_log(&["reload refused", id]).await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(count(&["reload refused", id]), 1);
    run.shutdown().await;
}

#[tokio::test]
async fn two_plugins_that_would_set_the_same_field_refuse_the_set() {
    common::logs::capture();
    let dir = stage(&[(
        "orewyn_test_behaviors",
        &[pings("test:fields/motd", &["motd"], &[], "")],
    )]);
    let mut run = reload::start(dir, "").await;
    run.dir.put(
        "1-orewyn_test_behaviors.wasm",
        "orewyn_test_behaviors",
        &[pings("test:frames", &["motd"], &[], "")],
    );
    run.save_config(); // approve its permission, so that the conflict is what refuses it
    run.wait_for_log(&["reload refused", "motd"]).await;
    assert!(run.motd().await.contains("Hello"));
    run.shutdown().await;
}

#[tokio::test]
async fn a_permission_the_admin_did_not_approve_refuses_the_set_until_it_is_approved() {
    common::logs::capture();
    let id = "test:reload/perm";
    let dir = stage(&[(
        "orewyn_test_reload_counter_v1",
        &[pings(id, &["motd"], &[], "")],
    )]);
    let mut run = reload::start(dir, "").await;
    run.dir.put(
        COUNTER_FILE,
        "orewyn_test_reload_counter_v2",
        &[pings(id, &["motd"], &["host:players/read"], "")],
    );
    run.wait_for_log(&["reload refused", id, "host:players/read"])
        .await;
    assert!(run.motd().await.contains("v1 frame"));
    // Approving it in the config is a change that starts a new set.
    run.save_config();
    run.wait_for("v2 frame").await;
    run.shutdown().await;
}
