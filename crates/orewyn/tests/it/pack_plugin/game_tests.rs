//! `host:tests/run`: a plugin runs, resets, clears and stops the game tests of data packs.

use std::path::Path;

use super::started;
use crate::block_based_tests::{pack, wired};
use crate::common::building::{state, state_of};
use crate::common::worlds::{message, seen};
use crate::test_command::endless;

/// `acme:pass`, which passes at once, and `acme:slow`, which does not end by itself.
fn tests(world: &Path) {
    pack(world, "pass", Some(&wired("accept", "")));
    pack(world, "slow", Some(&endless()));
    let json = world.join("datapacks/tests/data/acme/test_instance/slow.json");
    let long = r#"{"type":"minecraft:block_based","environment":"minecraft:default",
        "structure":"acme:slow","max_ticks":72000}"#;
    std::fs::write(json, long).unwrap();
}

#[tokio::test]
async fn a_plugin_runs_the_tests_of_data_packs_and_reads_their_results() {
    let (instance, mut ann, _folders) = started("pack-plugin-tests", tests).await;

    for (line, told) in [
        ("run acme:pass", "ended 1 acme:pass true Passed"),
        ("rerun", "ended 2 acme:pass true Passed"),
        (
            "run acme:none",
            "ended 3 acme:none false NotRun(\"Test acme:none could not be found\")",
        ),
    ] {
        ann.command(&format!("pack-game {line}")).await.unwrap();
        let heard = seen(&mut ann, 600).await;
        assert!(heard.contains(&message(told)), "{line}: {heard:?}");
    }
    // The structure is a step up and south of its test instance block.
    assert_eq!(ann.block_at(0, 65, 4), state_of("test_block[mode=start]"));

    ann.command("pack-game clear").await.unwrap();
    seen(&mut ann, 600).await;
    assert_eq!(ann.block_at(0, 65, 4), state("air"));
    assert_eq!(ann.block_at(0, 63, 3), state("air"));

    ann.command("pack-game run acme:slow").await.unwrap();
    seen(&mut ann, 600).await;
    ann.command("pack-game stop").await.unwrap();
    let heard = seen(&mut ann, 600).await;
    let stopped = message("ended 4 acme:slow true Stopped");
    assert!(heard.contains(&stopped), "{heard:?}");
    instance.shutdown().await;
}
