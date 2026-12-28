//! `/test`: an operator runs, resets, stops and clears the tests of a data pack.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::block_based_tests::{pack, wired};
use crate::common;

use std::path::Path;

use common::building::{joined, start, state, state_of, world};
use common::lists::Lists;
use common::worlds::{message, seen};
use orewyn::instance::Instance;
use orewyn::model::{Structure, StructureBlock};
use orewyn::tools::testclient::{Seen, TestClient};

async fn says(client: &mut TestClient, line: &str) -> Vec<Seen> {
    client.command(line).await.unwrap();
    seen(client, 1200).await
}

/// An operator in a creative world kept in `folder`. The lists are removed when they drop.
pub(crate) async fn operator(name: &str, folder: &Path) -> (Lists, Instance, TestClient) {
    let lists = Lists::new(name);
    let extra = lists.toml() + &world("creative", 0.5, Some(folder));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 600).await;
    (lists, instance, ann)
}

/// A structure whose log block neither passes nor fails a test, with an accept block.
pub(crate) fn endless() -> Structure {
    let mut structure = wired("log", "");
    structure.size = [3, 2, 3];
    let accept = wired("accept", "").blocks[2].clone();
    structure.blocks.push(StructureBlock {
        pos: [0, 1, 2],
        ..accept
    });
    structure
}

#[tokio::test]
async fn an_operator_runs_resets_and_clears_a_test_and_nobody_else_may() {
    let folder = tempfile::tempdir().unwrap();
    pack(folder.path(), "pass", Some(&wired("accept", "")));
    let (_lists, instance, mut ann) = operator("test-command", folder.path()).await;

    let running = message("Running 1 test(s)...");
    let passed = message("[green]acme:pass passed! (0ms / 0gameticks)");
    let got = says(&mut ann, "test run acme:pass").await;
    assert_eq!(got, [running.clone(), passed.clone()]);
    // The block is three south of Ann on the ground, the structure a step up and south.
    assert_eq!(ann.block_at(0, 65, 4), state_of("test_block[mode=start]"));
    assert_eq!(ann.block_at(0, 64, 4), state("stone"));

    let got = says(&mut ann, "test runclosest").await;
    assert_eq!(got, [running, passed]);
    let got = says(&mut ann, "test resetclosest").await;
    assert_eq!(got, [message("Reset 1 structure(s)")]);
    assert_eq!(ann.block_at(0, 65, 4), state_of("test_block[mode=start]"));

    let got = says(&mut ann, "test clearall").await;
    assert_eq!(got, [message("Cleared 1 structure(s)")]);
    for [x, y, z] in [[0, 63, 3], [0, 65, 4], [0, 64, 4]] {
        assert_eq!(ann.block_at(x, y, z), state("air"), "{x} {y} {z}");
    }
    for (line, answer) in [
        ("test clearall 5", "Could not find any tests to clear"),
        ("test resetclosest", "Could not find any tests to reset"),
        ("test runclosest", "No tests found"),
        ("test run acme:none", "Test acme:none could not be found"),
    ] {
        assert_eq!(says(&mut ann, line).await, [message(answer)], "{line}");
    }

    let mut bob = joined(&instance, "Bob").await;
    seen(&mut bob, 600).await;
    let got = says(&mut bob, "test run acme:pass").await;
    let unknown = message("Unknown or incomplete command: test");
    assert_eq!(got, [unknown]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_stopped_test_reports_nothing() {
    let folder = tempfile::tempdir().unwrap();
    // Only the 40 ticks end it.
    pack(folder.path(), "slow", Some(&endless()));
    let json = folder
        .path()
        .join("datapacks/tests/data/acme/test_instance/slow.json");
    let longer = std::fs::read_to_string(&json)
        .unwrap()
        .replace("\"max_ticks\":5", "\"max_ticks\":40");
    std::fs::write(&json, longer).unwrap();
    let (_lists, instance, mut ann) = operator("test-stop", folder.path()).await;

    ann.command("test run acme:slow").await.unwrap();
    ann.command("test stop").await.unwrap();
    assert_eq!(
        seen(&mut ann, 3500).await,
        [message("Running 1 test(s)...")]
    );
    // Left alone, the same test times out.
    let got = says(&mut ann, "test runclosest").await;
    assert_eq!(got, [message("Running 1 test(s)...")]);
    let failed = "[red]acme:slow failed! Didn't succeed or fail within 40 ticks";
    assert_eq!(seen(&mut ann, 2500).await, [message(failed)]);
    instance.shutdown().await;
}
