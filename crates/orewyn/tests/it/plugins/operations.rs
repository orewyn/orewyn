//! `host:instance/backups`, `pregeneration` and `profiler`: a plugin backs the worlds up,
//! steers a pre-generation run and measures the plugins.

use crate::common::clock;
use crate::common::clock::count_ticks;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;

use crate::common;
use common::building::{providers, world};
use common::logs;
use common::plugins;

/// Runs the console line until a later line of the log has `answer` in it: what a plugin reads
/// is a tick old, and copies and chunks take their time.
async fn until(instance: &Instance, line: &str, answer: &str) {
    let from = logs::lines().len();
    for _ in 0..600 {
        instance.command(line);
        clock::sleep(Duration::from_millis(100)).await;
        if logs::has_line_since(from, &[answer]) {
            return;
        }
    }
    panic!("`{line}` did not answer `{answer}`: {:#?}", logs::lines());
}

/// The flat test world in `dir`, backed up beside it.
fn config(dir: &Path) -> String {
    let folder = dir.join("backups").display().to_string();
    let runs = dir.join("pregenerate.json").display().to_string();
    let world = world("creative", 0.5, Some(&dir.join("world")));
    format!("pregenerate-file = {runs:?}\n{world}[backup]\nfolder = {folder:?}\n")
}

async fn started(dir: &Path) -> Instance {
    logs::capture();
    let packages = common::packages::package_of("orewyn_test_operations");
    let config = plugins::config(&packages, &config(dir));
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

#[tokio::test]
async fn a_plugin_starts_a_backup_and_learns_how_it_ended() {
    let dir = tempfile::tempdir().unwrap();
    let instance = started(dir.path()).await;
    until(&instance, "copies", "copies 0 none []").await;
    // The world is new, so the first save makes something to back up.
    instance.command("save-all");
    until(&instance, "copy", "asked").await;
    // The name of the new backup is both how it ended and the list.
    until(&instance, "copies", "copies 1 ").await;
    let names = orewyn::storage::backup::list(&dir.path().join("backups")).unwrap();
    until(
        &instance,
        "copies",
        &format!("copies 1 {0} [{0}]", names[0]),
    )
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_starts_pauses_resumes_and_cancels_a_pregeneration() {
    let dir = tempfile::tempdir().unwrap();
    let instance = started(dir.path()).await;
    until(&instance, "suspend", "is not being pregenerated").await;
    instance.command("generate 640");
    until(&instance, "progress", "of 6561 false").await;
    until(&instance, "generate 16", "is being pregenerated already").await;
    instance.command("suspend");
    until(&instance, "progress", "of 6561 true").await;
    until(&instance, "suspend", "is paused").await;
    instance.command("carry");
    until(&instance, "progress", "of 6561 false").await;
    instance.command("drop");
    until(&instance, "progress", "progress none").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_profiles_the_plugins_and_reads_the_report() {
    let dir = tempfile::tempdir().unwrap();
    let instance = started(dir.path()).await;
    until(&instance, "costs", "costs none").await;
    until(&instance, "enough", "the profiler is not running").await;
    instance.command("measure");
    until(&instance, "measure", "the profiler runs already").await;
    instance.command("enough");
    until(&instance, "costs", "costs true test:operations").await;
    instance.shutdown().await;
}
