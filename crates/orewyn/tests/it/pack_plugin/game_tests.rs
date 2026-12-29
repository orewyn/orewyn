//! `host:tests/run`: a plugin runs, resets, clears and stops the game tests of data packs.

use std::path::Path;

use super::started;
use crate::block_based_tests::{pack, wired};
use crate::common::answers::seen_until;
use crate::common::building::passes;
use crate::common::worlds::message;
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
        let told = message(told);
        seen_until(&mut ann, |heard| heard.contains(&told)).await;
    }
    // The structure is a step up and south of its test instance block.
    passes(&mut ann, [0, 65, 4], "test_block[mode=start]").await;

    ann.command("pack-game clear").await.unwrap();
    passes(&mut ann, [0, 65, 4], "air").await;
    passes(&mut ann, [0, 63, 3], "air").await;

    ann.command("pack-game run acme:slow").await.unwrap();
    // It runs once its structure stands.
    passes(&mut ann, [0, 65, 4], "test_block[mode=start]").await;
    ann.command("pack-game stop").await.unwrap();
    let stopped = message("ended 4 acme:slow true Stopped");
    seen_until(&mut ann, |heard| heard.contains(&stopped)).await;
    instance.shutdown().await;
}
