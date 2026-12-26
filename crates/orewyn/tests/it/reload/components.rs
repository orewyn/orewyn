//! Component schema versions at a reload: the rows carry over with no plugin
//! code, a new layout is migrated, and a set that breaks a rule is refused
//! ([ADR-0063](../../../../docs/adr/ADR-0063-component-versions-and-the-reader-rule.md),
//! [ADR-0064](../../../../docs/adr/ADR-0064-migrations-on-column-copies.md)).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::plugins::{manifest, stage};
use common::reload::{self, Running};
use common::sets::join;

const FILE: &str = "0-orewyn_test_reload_components_v1.wasm";
const READER_FILE: &str = "1-orewyn_test_reload_plain_v1.wasm";
const ID: &str = "test:scores";
const REQUESTS: &str = "[permissions]\nrequest = [\"host:log/write\", \"host:players/read\"]\n\
    [events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n";

/// The scores plugin at version 1: a four byte row, written for each player.
fn v1() -> String {
    manifest(
        ID,
        &format!(
            "{REQUESTS}[components.\"test:score\"]\nsize = 4\n\
             [queries.players]\nread = [\"host:player/profile\"]\nwrite = [\"test:score\"]\n"
        ),
    )
}

/// The scores plugin with a component table of the test's choosing.
fn v2(component: &str) -> String {
    manifest(
        ID,
        &format!(
            "{REQUESTS}{component}[queries.scored]\nread = [\"test:score\"]\n\
             read-versions = {{ \"test:score\" = 2 }}\n"
        ),
    )
}

const VERSION_2: &str = "[components.\"test:score\"]\nsize = 8\nversion = 2\nmigrates-from = [1]\n";

/// A plugin that reads `test:score` at the given version.
fn reader(version: u32) -> String {
    manifest(
        "test:reader",
        &format!(
            "[permissions]\nrequest = [\"host:log/write\"]\n\
             [queries.s]\nread = [\"test:score\"]\nread-versions = {{ \"test:score\" = {version} }}\n"
        ),
    )
}

async fn running(with_reader: bool) -> Running {
    common::logs::capture();
    let mut packages: Vec<(&str, Vec<String>)> =
        vec![("orewyn_test_reload_components_v1", vec![v1()])];
    if with_reader {
        packages.push(("orewyn_test_reload_plain_v1", vec![reader(1)]));
    }
    let staged: Vec<(&str, &[String])> = packages.iter().map(|(k, m)| (*k, m.as_slice())).collect();
    let mut run = reload::start(stage(&staged), "").await;
    let _ = &mut run;
    run
}

async fn refused(run: &Running, why: &str) {
    run.wait_for_log(&["reload refused", why]).await;
    assert!(
        run.motd().await.contains("v1 scores 1"),
        "the old plugin keeps running"
    );
}

#[tokio::test]
async fn rows_are_migrated_and_carried_over_with_no_plugin_code() {
    let run = running(false).await;
    let _ann = join(&run).await;
    run.wait_for("v1 scores 1").await;
    let mut run = run;
    run.dir
        .put(FILE, "orewyn_test_reload_components_v2", &[v2(VERSION_2)]);
    run.wait_for_log(&["reload applied", ID]).await;
    // Ticks without a ping pass first: the column is sent to the new copy once, and the plugin
    // must still know the row when the list asks later.
    tokio::time::sleep(Duration::from_millis(200)).await;
    run.wait_for("v2 score 42 bonus 84").await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_layout_change_without_a_higher_version_is_refused() {
    let run = running(false).await;
    let _ann = join(&run).await;
    run.wait_for("v1 scores 1").await;
    let mut run = run;
    let same = "[components.\"test:score\"]\nsize = 8\n";
    run.dir
        .put(FILE, "orewyn_test_reload_components_v2", &[v2(same)]);
    refused(&run, "without a higher version").await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_version_with_no_migration_from_the_running_one_is_refused() {
    let run = running(false).await;
    let _ann = join(&run).await;
    run.wait_for("v1 scores 1").await;
    let mut run = run;
    let none = "[components.\"test:score\"]\nsize = 8\nversion = 2\nmigrates-from = []\n";
    run.dir
        .put(FILE, "orewyn_test_reload_components_v2", &[v2(none)]);
    refused(&run, "does not migrate from it").await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_plugin_that_lists_a_migration_but_exports_none_is_refused() {
    let run = running(false).await;
    let _ann = join(&run).await;
    run.wait_for("v1 scores 1").await;
    let mut run = run;
    // The code of version 1 has no `orewyn:lifecycle/migrate`.
    run.dir
        .put(FILE, "orewyn_test_reload_components_v1", &[v2(VERSION_2)]);
    refused(&run, "exports no orewyn:lifecycle/migrate").await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_lower_version_is_refused() {
    common::logs::capture();
    let mut run = reload::start(
        stage(&[("orewyn_test_reload_components_v2", &[v2(VERSION_2)])]),
        "",
    )
    .await;
    run.wait_for("v2 score 0 bonus 0").await;
    run.dir.put(
        "0-orewyn_test_reload_components_v2.wasm",
        "orewyn_test_reload_components_v1",
        &[v1()],
    );
    run.wait_for_log(&["reload refused", "cannot lower a schema version"])
        .await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_reader_that_reads_the_old_version_refuses_the_set_until_it_is_in_it() {
    let run = running(true).await;
    let _ann = join(&run).await;
    run.wait_for("v1 scores 1").await;
    let mut run = run;
    run.dir
        .put(FILE, "orewyn_test_reload_components_v2", &[v2(VERSION_2)]);
    refused(&run, "put the reader in the same set").await;
    // The same set with the reader at version 2 applies.
    run.dir
        .put(READER_FILE, "orewyn_test_reload_plain_v1", &[reader(2)]);
    run.wait_for("v2 score 42 bonus 84").await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_dropped_component_must_be_listed() {
    let run = running(false).await;
    let _ann = join(&run).await;
    run.wait_for("v1 scores 1").await;
    let mut run = run;
    let gone = manifest(ID, REQUESTS);
    run.dir.put(FILE, "orewyn_test_reload_plain_v2", &[gone]);
    refused(&run, "no longer defines").await;
    let listed = manifest(
        ID,
        &format!("dropped-components = [\"test:score\"]\n{REQUESTS}"),
    );
    run.dir.put(FILE, "orewyn_test_reload_plain_v2", &[listed]);
    run.wait_for("v2 frame").await;
    run.shutdown().await;
}

#[tokio::test]
async fn a_component_that_another_plugin_reads_cannot_be_dropped() {
    let run = running(true).await;
    let _ann = join(&run).await;
    run.wait_for("v1 scores 1").await;
    let mut run = run;
    let listed = manifest(
        ID,
        &format!("dropped-components = [\"test:score\"]\n{REQUESTS}"),
    );
    run.dir.put(FILE, "orewyn_test_reload_plain_v2", &[listed]);
    refused(&run, "test:reader uses the component test:score").await;
    run.shutdown().await;
}
