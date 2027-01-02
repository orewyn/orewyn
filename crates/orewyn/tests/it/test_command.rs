//! `/test`: an operator runs, resets, stops and clears the tests of a data pack.

use crate::block_based_tests::screen::{rest, through};
use crate::block_based_tests::{pack, wired};
use crate::common;
use crate::common::scene;

use std::path::Path;

use common::answers::seen_until;
use common::building::{joined, passes, state, state_of, world};
use common::lists::Lists;
use common::movement::PATIENCE;
use common::worlds::{message, messages_until, nothing_for};
use orewyn::instance::Instance;
use orewyn::model::{Structure, StructureBlock};
use orewyn::tools::testclient::{Seen, TestClient};

/// What the client sees of a command whose answer ends in `last`.
async fn says(client: &mut TestClient, line: &str, last: &str) -> Vec<Seen> {
    client.command(line).await.unwrap();
    through(client, |s| *s == message(last)).await
}

/// An operator in a creative world kept in `folder`. The lists are removed when they drop.
pub(crate) async fn operator(name: &str, folder: &Path) -> (Lists, Instance, TestClient) {
    let lists = Lists::new(name);
    let extra = lists.toml() + &world("creative", 0.5, Some(folder));
    let instance = scene::start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    rest(&mut ann).await;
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
    let done = "[green]acme:pass passed! (0ms / 0gameticks)";
    let passed = message(done);
    let got = says(&mut ann, "test run acme:pass", done).await;
    assert_eq!(got, [running.clone(), passed.clone()]);
    // The block is three south of Ann on the ground, the structure a step up and south.
    passes(&mut ann, [0, 65, 4], "test_block[mode=start]").await;
    passes(&mut ann, [0, 64, 4], "stone").await;
    assert_eq!(ann.block_at(0, 65, 4), state_of("test_block[mode=start]"));
    assert_eq!(ann.block_at(0, 64, 4), state("stone"));

    let got = says(&mut ann, "test runclosest", done).await;
    assert_eq!(got, [running, passed]);
    let reset = "Reset 1 structure(s)";
    let got = says(&mut ann, "test resetclosest", reset).await;
    assert_eq!(got, [message(reset)]);
    assert_eq!(ann.block_at(0, 65, 4), state_of("test_block[mode=start]"));

    let cleared = "Cleared 1 structure(s)";
    let got = says(&mut ann, "test clearall", cleared).await;
    assert_eq!(got, [message(cleared)]);
    for [x, y, z] in [[0, 63, 3], [0, 65, 4], [0, 64, 4]] {
        passes(&mut ann, [x, y, z], "air").await;
        assert_eq!(ann.block_at(x, y, z), state("air"), "{x} {y} {z}");
    }
    for (line, answer) in [
        ("test clearall 5", "Could not find any tests to clear"),
        ("test resetclosest", "Could not find any tests to reset"),
        ("test runclosest", "No tests found"),
        ("test run acme:none", "Test acme:none could not be found"),
    ] {
        let got = says(&mut ann, line, answer).await;
        assert_eq!(got, [message(answer)], "{line}");
    }

    let mut bob = joined(&instance, "Bob").await;
    rest(&mut bob).await;
    let unknown = "Unknown or incomplete command: test";
    let got = says(&mut bob, "test run acme:pass", unknown).await;
    assert_eq!(got, [message(unknown)]);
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
    let running = message("Running 1 test(s)...");
    let got = seen_until(&mut ann, |got| got.contains(&running)).await;
    assert_eq!(got, [running]);
    nothing_for(&mut ann, 3500, |_| true).await;
    // Left alone, the same test times out.
    ann.command("test runclosest").await.unwrap();
    let failed = "[red]acme:slow failed! Didn't succeed or fail within 40 ticks";
    let got = messages_until(&mut ann, failed, PATIENCE).await;
    assert_eq!(got, ["Running 1 test(s)...", failed]);
    instance.shutdown().await;
}
