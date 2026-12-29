//! Test blocks and test instance blocks: what their screens keep, and a run of a test.

use crate::common;

use crate::block_based_tests::run;
use crate::block_based_tests::screen::{send, through};
use crate::common::answers::until_client;
use common::building::{joined, passes, place, seen_until_ack, start, state, state_of, world};
use common::lists::Lists;
use common::worlds::message;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::Nbt;
use orewyn::tools::testclient::protocol::generated::types::{TestBlockMode, TestInstanceAction};
use orewyn::tools::testclient::{Seen, TestClient};

/// Where the block of a placement on `[x, 62, 2]` goes.
pub(crate) fn above(x: i32) -> [i32; 3] {
    [x, 63, 2]
}

/// A creative world with Ann, an operator, who has placed `block` at `above(1)`.
pub(crate) async fn placed(name: &str, block: &str) -> (Instance, TestClient) {
    let lists = Lists::new(name);
    let extra = lists.toml() + &world("creative", 0.5, None);
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, block, [1, 62, 2], 1).await;
    seen_until_ack(&mut ann, 1).await;
    (instance, ann)
}

/// A string of the block entity at `at`, under the keys of `path`.
fn held(client: &TestClient, [x, y, z]: [i32; 3], path: &[&str]) -> Option<String> {
    let (_, mut nbt) = client.block_entity_at(x, y, z)?;
    for key in path {
        nbt = match nbt {
            Some(Nbt::Compound(c)) => c.get(key).cloned(),
            _ => None,
        };
    }
    nbt?.as_str().map(str::to_owned)
}

#[tokio::test]
async fn a_test_block_keeps_what_its_screen_sets() {
    let (instance, mut ann) = placed("test-block", "test_block").await;
    let at = above(1);
    // The client makes the block entity of a placed block from the state.
    assert_eq!(ann.block_at(1, 63, 2), state_of("test_block[mode=start]"));
    ann.set_test_block(at, TestBlockMode::Log, "hello")
        .await
        .unwrap();
    let log = state_of("test_block[mode=log]");
    until_client(&mut ann, |c| {
        c.block_at(1, 63, 2) == log
            && held(c, at, &["mode"]).as_deref() == Some("log")
            && held(c, at, &["message"]).as_deref() == Some("hello")
    })
    .await;
    assert_eq!(ann.block_at(1, 63, 2), state_of("test_block[mode=log]"));
    assert_eq!(held(&ann, at, &["mode"]).as_deref(), Some("log"));
    assert_eq!(held(&ann, at, &["message"]).as_deref(), Some("hello"));
    instance.shutdown().await;
}

#[tokio::test]
async fn always_pass_runs_and_reports() {
    let (instance, mut ann) = placed("game-test", "test_instance_block").await;
    let at = above(1);
    let pass = "minecraft:always_pass";
    send(&mut ann, TestInstanceAction::Query, pass, [0; 3]).await;
    let asked = through(&mut ann, |s| matches!(s, Seen::TestStatus(..))).await;
    let [Seen::TestStatus(description, size)] = asked.as_slice() else {
        panic!("{asked:?}");
    };
    assert!(
        description.contains("[blue]minecraft:always_pass"),
        "{description}"
    );
    assert_eq!(*size, Some([1, 1, 1]));

    send(&mut ann, TestInstanceAction::Set, pass, [0; 3]).await;
    until_client(&mut ann, |c| {
        held(c, at, &["data", "test"]).as_deref() == Some(pass)
    })
    .await;
    let test = held(&ann, at, &["data", "test"]);
    assert_eq!(test.as_deref(), Some("minecraft:always_pass"));

    let got = run(&mut ann, pass).await;
    let passed = message("[green]minecraft:always_pass passed! (0ms / 0gameticks)");
    let starting = message("test_instance_block.starting(minecraft:always_pass)");
    assert_eq!(got, [starting, passed]);
    let finished = |c: &TestClient| held(c, at, &["data", "status"]);
    until_client(&mut ann, |c| finished(c).as_deref() == Some("finished")).await;
    let status = held(&ann, at, &["data", "status"]);
    assert_eq!(status.as_deref(), Some("finished"));
    // Barriers closed the structure in, and the pass took them away.
    passes(&mut ann, [2, 64, 3], "air").await;
    assert_eq!(ann.block_at(2, 64, 3), state("air"));
    send(&mut ann, TestInstanceAction::Reset, pass, [0; 3]).await;
    until_client(&mut ann, |c| finished(c).as_deref() == Some("cleared")).await;
    assert_eq!(ann.block_at(2, 64, 3), state("air"));
    let status = held(&ann, at, &["data", "status"]);
    assert_eq!(status.as_deref(), Some("cleared"));
    instance.shutdown().await;
}

#[tokio::test]
async fn an_unknown_test_does_not_run() {
    let (instance, mut ann) = placed("no-test", "test_instance_block").await;
    let got = run(&mut ann, "minecraft:nothing").await;
    let error = message("test_instance_block.error.no_test(1,63,2)");
    assert_eq!(got, [error]);
    instance.shutdown().await;
}
