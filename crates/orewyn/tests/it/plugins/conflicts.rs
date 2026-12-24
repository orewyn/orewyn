//! The conflict report at start, the rank list and `--check-plugins`.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{self, Dir, manifest, pings, stage};
use orewyn::instance::Instance;

fn crowd() -> Dir {
    stage(&[(
        "orewyn_test_behaviors",
        &[
            pings("test:c/a", &["motd", "max"], &[], ""),
            pings("test:c/b", &["motd", "max"], &[], ""),
            pings("test:c/c", &["motd"], &[], ""),
        ],
    )])
}

async fn refused(dir: &Dir, extra: &str) -> String {
    match plugins::try_start(dir, extra, Vec::new()).await {
        Ok(_) => panic!("should not start"),
        Err(e) => format!("{e:#}"),
    }
}

#[tokio::test]
async fn the_report_names_each_field_each_plugin_and_both_fixes() {
    let why = refused(&crowd(), "").await;
    for needle in [
        "motd",
        "max",
        "test:c/a",
        "test:c/b",
        "test:c/c",
        "events.rank",
        "band",
    ] {
        assert!(why.contains(needle), "{needle} is missing from {why}");
    }
}

#[tokio::test]
async fn a_rank_list_resolves_the_conflicts_and_check_plugins_agrees() {
    let dir = crowd();
    let rank = "[events]\nrank = [\"test:c/a\", \"test:c/b\", \"test:c/c\"]\n";
    assert!(plugins::try_start(&dir, rank, Vec::new()).await.is_ok());
    let without = Instance::check_plugins(&plugins::config(&dir, ""), Vec::new()).unwrap();
    assert!(without.errors.len() >= 2, "{without}");
    let with = Instance::check_plugins(&plugins::config(&dir, rank), Vec::new()).unwrap();
    assert!(with.errors.is_empty(), "{with}");
}

#[tokio::test]
async fn moving_one_plugin_to_another_band_resolves_a_conflict() {
    let dir = stage(&[(
        "orewyn_test_behaviors",
        &[
            pings("test:m/a", &["motd"], &[], ""),
            pings("test:m/b", &["motd"], &[], ""),
        ],
    )]);
    assert!(refused(&dir, "").await.contains("motd"));
    let dir = dir.set("test:m/b", "band = \"protection\"");
    assert!(plugins::try_start(&dir, "", Vec::new()).await.is_ok());
}

fn allowing() -> String {
    manifest(
        "test:allow/x",
        "[permissions]\nrequest = [\"host:log/write\"]\n\
         [events.\"orewyn:player/login\"]\ndecide = { cancel = [\"allow\"] }\n",
    )
}

#[tokio::test]
async fn allow_outside_the_admin_band_stops_the_start() {
    let dir = stage(&[("orewyn_test_behaviors", &[allowing()])]);
    let why = refused(&dir, "").await;
    assert!(
        why.contains("test:allow/x") && why.contains("admin"),
        "{why}"
    );
    let dir = dir.set("test:allow/x", "band = \"admin\"");
    assert!(plugins::try_start(&dir, "", Vec::new()).await.is_ok());
}
