//! A plugin that provides contracts and hears events, beside a native one.

use crate::common;
use crate::common::clock;
use crate::plugin::graph::Listed;

use std::time::Duration;

use common::logs;
use common::plugins::{self, Dir};
use common::provider::{CALLER, ENGINE, dir, with_caller};
use common::worlds::join;
use orewyn::plugin::host::NativePlugin;
use orewyn::tools::testclient::TestClient;

async fn list(instance: &orewyn::instance::Instance) -> String {
    let mut c = TestClient::connect(instance.local_addr()).await.unwrap();
    c.status().await.unwrap().to_string()
}

async fn wait_for(instance: &orewyn::instance::Instance, part: &str) -> String {
    let mut last = String::new();
    for _ in 0..60 {
        last = list(instance).await;
        if last.contains(part) {
            return last;
        }
        clock::sleep(Duration::from_millis(100)).await;
    }
    panic!("the server list never had `{part}`; last was `{last}`");
}

async fn refused(dir: &Dir, natives: Vec<Box<dyn NativePlugin>>) -> String {
    match plugins::try_start(dir, "", natives).await {
        Ok(_) => panic!("the start should have been refused"),
        Err(e) => format!("{e:#}"),
    }
}

#[tokio::test]
async fn both_engine_contracts_answer_and_the_event_decision_reaches_a_client() {
    let dir = dir(|m| m);
    let instance = plugins::start(&dir, "").await;
    let _player = join(&instance, "Ann").await.0;
    let seen = wait_for(&instance, "speed 4, boosted 7, stand yes").await;
    assert!(seen.contains("Engine on, base speed 4"), "{seen}");
    instance.shutdown().await;
}

#[tokio::test]
async fn disabling_the_plugin_makes_both_contracts_unavailable() {
    let dir = dir(|m| m).toggle(ENGINE, false);
    let instance = plugins::start(&dir, "").await;
    let _player = join(&instance, "Ann").await.0;
    clock::sleep(Duration::from_millis(800)).await;
    let seen = list(&instance).await;
    // The caller still runs (its contracts are optional), but every call fails.
    assert!(!seen.contains("speed 4"), "{seen}");
    assert!(!seen.contains("Engine on"), "{seen}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hard_dependent_is_disabled_with_the_plugin() {
    let dir = with_caller(|m| m, |m| m.replace("[optional]", "[requires]")).toggle(ENGINE, false);
    let instance = plugins::start(&dir, "").await;
    let off: Vec<String> = instance
        .load_report()
        .disabled
        .iter()
        .map(|(id, _)| id.clone())
        .collect();
    assert!(
        off.contains(&ENGINE.to_owned()) && off.contains(&CALLER.to_owned()),
        "{off:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn one_plugin_provides_and_hears_and_a_kind_key_only_warns() {
    logs::capture();
    let dir = dir(|m| {
        m.replace(
            "id = \"example:engines\"",
            "id = \"example:engines\"\nkind = \"extension\"",
        )
    });
    let instance = plugins::start(&dir, "").await;
    let _player = join(&instance, "Ann").await.0;
    wait_for(&instance, "speed 4, boosted 7, stand yes").await;
    assert!(instance.load_report().disabled.is_empty());
    assert!(logs::has_line(&["the manifest has the key `kind`", ENGINE]));
    instance.shutdown().await;
}

#[tokio::test]
async fn two_providers_of_the_exclusive_engine_contract_stop_the_start_and_both_are_named() {
    let dir = dir(|m| m);
    let other = "id = \"test:native-motion\"\nversion = \"1.0.0\"\n\
                 [provides]\n\"test:engine-motion/api\" = \"1.0.0\"\n";
    let why = refused(&dir, vec![Box::new(Listed(other))]).await;
    assert!(
        why.contains(ENGINE)
            && why.contains("test:native-motion")
            && why.contains("test:engine-motion/api"),
        "{why}"
    );
}
