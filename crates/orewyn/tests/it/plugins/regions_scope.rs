//! Region scope: how a plugin gets it, what refuses it, and what stays global.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{self, region, stage, world};
use common::regions::{REGION_SCOPE, REGIONS, fly_to};
use common::worlds::{join, seen};
use orewyn::tools::testclient::TestClient;

/// The `started at <scope> scope` line of the plugin, from its own log.
async fn started_at(kind: &str, set: &str, preset: bool) -> String {
    common::logs::capture();
    let manifest = region("counter", &["region"], "")
        .replace("kind = \"extension\"", &format!("kind = \"{kind}\""));
    let mut dir = stage(&[("orewyn_test_regions", &[manifest])]);
    if !set.is_empty() {
        dir = dir.set("test:region-counter", set);
    }
    if preset {
        dir = dir.preset("performance");
    }
    let instance = plugins::start(&dir, REGIONS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let _ = seen(&mut ann, 500).await;
    instance.shutdown().await;
    common::logs::lines()
        .iter()
        .rev()
        .find(|l| l.contains("test:region-counter started at"))
        .cloned()
        .unwrap_or_default()
}

// One test: the log is shared by the tests of a file, and the three runs use one plugin.
#[tokio::test]
async fn the_preset_puts_region_safe_first_party_plugins_at_region_scope_and_an_explicit_scope_wins()
 {
    // The preset picks region scope only for a foundation, and a test plugin cannot be one
    // without an engine contract: `placement::tests` in orewyn-host covers that half.
    let line = started_at("extension", "scope = \"region\"", true).await;
    assert!(line.contains("started at region scope, region 1"), "{line}");
    let line = started_at("extension", "", true).await;
    assert!(line.contains("started at instance scope"), "{line}");
}

#[tokio::test]
async fn a_provider_without_a_handle_in_a_function_is_refused_at_region_scope_with_its_name() {
    let dir = stage(&[(
        "orewyn_test_unroutable",
        &[world(
            "test:unroutable",
            "extension",
            &["region"],
            "[provides]\n\"test:unroutable/api\" = \"1.0.0\"",
        )],
    )])
    .set("test:unroutable", REGION_SCOPE);
    let why = match plugins::try_start(&dir, REGIONS, Vec::new()).await {
        Ok(_) => panic!("the start should have been refused"),
        Err(e) => format!("{e:#}"),
    };
    assert!(
        why.contains("test:unroutable") && why.contains("ping"),
        "{why}"
    );
}

#[tokio::test]
async fn the_player_count_of_the_server_list_spans_all_regions() {
    let dir = stage(&[("orewyn_test_regions", &[region("tell", &["region"], "")])])
        .set("test:region-tell", REGION_SCOPE);
    let instance = plugins::start(&dir, REGIONS).await;
    let (_ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    fly_to(&mut bob, 600.0).await;
    let _ = seen(&mut bob, 400).await;
    let mut c = TestClient::connect(instance.local_addr()).await.unwrap();
    let status = c.status().await.unwrap();
    assert_eq!(status["players"]["online"], 2, "{status}");
    instance.shutdown().await;
}

/// What Ann and Bob are told when the plugin `name` runs at `scope`; Bob is far from Ann.
async fn told(name: &str, scope: &str) -> Vec<String> {
    let id = format!("test:region-{name}");
    let dir = stage(&[("orewyn_test_regions", &[region(name, &["region"], "")])])
        .set(&id, &format!("scope = \"{scope}\""));
    let instance = plugins::start(&dir, REGIONS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let mut out = common::regions::texts(&seen(&mut ann, 400).await);
    let (mut bob, _) = join(&instance, "Bob").await;
    fly_to(&mut bob, 600.0).await;
    out.extend(common::regions::texts(&seen(&mut bob, 500).await));
    instance.shutdown().await;
    out
}

#[tokio::test]
async fn a_plugin_that_depends_on_its_player_only_gives_the_same_answers_at_every_scope() {
    let mut all = Vec::new();
    for scope in ["instance", "world", "region"] {
        let mut got = told("honest", scope).await;
        got.sort();
        // A player that moves to another region is met by a new copy: the same words again.
        got.dedup();
        all.push(got);
    }
    assert_eq!(all[0], ["hello Ann", "hello Bob"]);
    assert!(all.windows(2).all(|w| w[0] == w[1]), "{all:?}");
}

#[tokio::test]
async fn a_plugin_that_keeps_global_state_but_calls_itself_region_safe_gives_other_answers() {
    let instance = told("wrong", "instance").await;
    let region = told("wrong", "region").await;
    assert_ne!(instance, region, "{instance:?} {region:?}");
}
