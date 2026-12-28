//! `host:entities`: a plugin makes loose items, experience orbs, primed TNT, projectiles,
//! falling blocks and minecarts that the core runs, and finds, takes and pushes them.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;

use common::building::{joined, providers, world};
use common::plugins::{self, Dir};
use common::worlds::{entity_kind, seen};
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

async fn start(dir: &Dir) -> Instance {
    common::logs::capture();
    let config = plugins::config(dir, &world("creative", 0.5, None));
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap()
}

/// Sends a command and reads the messages up to the one that starts with `last`.
async fn run(client: &mut TestClient, command: &str, last: &str) -> Vec<String> {
    client.command(command).await.unwrap();
    let mut said = Vec::new();
    while said.last().is_none_or(|m: &String| !m.starts_with(last)) {
        match client.next_seen(Duration::from_secs(10)).await.unwrap() {
            Some(Seen::Message(m)) => said.push(m),
            Some(_) => {}
            None => panic!("no `{last}`: {said:?} {:#?}", common::logs::lines()),
        }
    }
    said
}

fn shows(client: &TestClient, name: &str) -> bool {
    let kind = entity_kind(name);
    client.entities().any(|e| e.kind == kind)
}

#[tokio::test]
async fn a_plugin_makes_finds_takes_and_pushes_what_the_core_runs() {
    let dir = plugins::package_of("orewyn_test_entities");
    let instance = start(&dir).await;
    let mut ann = joined(&instance, "Ann").await;
    // The reads are published from the tick after the plugin's import.
    run(&mut ann, "made build", "built").await;
    seen(&mut ann, 500).await;

    let said = run(&mut ann, "made spawn", "spawned").await;
    assert_eq!(said.last().unwrap(), "spawned, refused [true, true, true]");
    seen(&mut ann, 500).await;
    for name in ["item", "tnt", "arrow", "minecart"] {
        assert!(shows(&ann, name), "no {name}: {:#?}", common::logs::lines());
    }
    // The fuse of 40 ticks ends and the sand lands.
    seen(&mut ann, 3000).await;
    assert!(!shows(&ann, "tnt"));

    let said = run(&mut ann, "made found", "done").await;
    assert_eq!(
        said,
        [
            "item minecraft:diamond 3",
            "cart minecart moved=false",
            "done, fell=true"
        ]
    );
    run(&mut ann, "made act", "acted").await;
    seen(&mut ann, 1500).await;
    let said = run(&mut ann, "made found", "done").await;
    assert_eq!(
        said,
        [
            "cart minecart moved=true",
            "chest minecraft:diamond 2",
            "done, fell=true"
        ]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_picks_up_the_experience_that_a_plugin_drops() {
    let dir = plugins::package_of("orewyn_test_entities");
    let instance = start(&dir).await;
    let mut ann = joined(&instance, "Ann").await;
    // A player in creative takes no orbs.
    instance.command("gamemode survival Ann");
    seen(&mut ann, 500).await;

    let said = run(&mut ann, "made orbs", "dropped").await;
    assert_eq!(said.last().unwrap(), "dropped, refused true");
    let got = seen(&mut ann, 3000).await;

    let total = got.iter().rev().find_map(|s| match s {
        Seen::Experience { total, .. } => Some(*total),
        _ => None,
    });
    assert_eq!(total, Some(10), "{got:?}");
    instance.shutdown().await;
}
