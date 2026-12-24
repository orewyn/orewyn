//! A plugin that is a foundation and an extension at once, and the rules for the kind.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::foundation::{CALLER, ENGINE, dir, engine_manifest, with_caller};
use common::plugins::{self, Dir};
use orewyn::kernel::PluginInstance;
use orewyn::plugin::host::{Idle, NativeContext, NativeFoundation};
use orewyn::tools::testclient::{LoginOutcome, TestClient};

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
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the server list never had `{part}`; last was `{last}`");
}

async fn join(instance: &orewyn::instance::Instance) -> TestClient {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login("Ann", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    client
}

async fn refused(dir: &Dir, natives: Vec<Box<dyn NativeFoundation>>) -> String {
    match plugins::try_start(dir, "", natives).await {
        Ok(_) => panic!("the start should have been refused"),
        Err(e) => format!("{e:#}"),
    }
}

/// A native foundation with a given manifest, for the rules that the host checks.
struct Native(&'static str);

impl NativeFoundation for Native {
    fn manifest(&self) -> &str {
        self.0
    }

    fn start(self: Box<Self>, _: &NativeContext) -> Result<Box<dyn PluginInstance>, String> {
        Ok(Box::new(Idle))
    }
}

#[tokio::test]
async fn both_engine_contracts_answer_and_the_event_decision_reaches_a_client() {
    let dir = dir(|m| m);
    let instance = plugins::start(&dir, "").await;
    let _player = join(&instance).await;
    let seen = wait_for(&instance, "speed 4, boosted 7, stand yes").await;
    assert!(seen.contains("Engine on, base speed 4"), "{seen}");
    instance.shutdown().await;
}

#[tokio::test]
async fn disabling_the_plugin_makes_both_contracts_unavailable() {
    let dir = dir(|m| m).toggle(ENGINE, false);
    let instance = plugins::start(&dir, "").await;
    let _player = join(&instance).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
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
async fn a_bad_kind_is_refused_with_the_plugin_id_and_the_reason() {
    let cases = [
        (
            "kind = [\"foundation\", \"extension\"]",
            "kind = []",
            "empty list",
        ),
        (
            "kind = [\"foundation\", \"extension\"]",
            "kind = [\"extension\", \"extension\"]",
            "`extension` twice",
        ),
        (
            "kind = [\"foundation\", \"extension\"]",
            "kind = \"extension\"",
            "needs the kind `foundation`",
        ),
    ];
    for (from, to, reason) in cases {
        let dir = dir(|m| m.replace(from, to));
        let why = refused(&dir, Vec::new()).await;
        assert!(
            why.contains(ENGINE) && why.contains(reason),
            "{reason}: {why}"
        );
    }
}

#[tokio::test]
async fn a_native_plugin_with_the_kind_extension_is_refused() {
    let dir = dir(|m| m).toggle(ENGINE, false);
    let both = "id = \"test:native-both\"\nversion = \"1.0.0\"\nkind = [\"foundation\", \"extension\"]\n\
                [provides]\n\"test:engine-collision/api\" = \"1.0.0\"\n";
    let why = refused(&dir, vec![Box::new(Native(both))]).await;
    assert!(
        why.contains("test:native-both") && why.contains("foundation` alone"),
        "{why}"
    );
}

#[tokio::test]
async fn two_providers_of_the_exclusive_engine_contract_stop_the_start_and_both_are_named() {
    let dir = dir(|m| m);
    let other = "id = \"test:native-motion\"\nversion = \"1.0.0\"\nkind = \"foundation\"\n\
                 [provides]\n\"test:engine-motion/api\" = \"1.0.0\"\n";
    let why = refused(&dir, vec![Box::new(Native(other))]).await;
    assert!(
        why.contains(ENGINE)
            && why.contains("test:native-motion")
            && why.contains("test:engine-motion/api"),
        "{why}"
    );
}

#[test]
fn the_engine_manifest_has_both_kinds() {
    let m = orewyn::plugin::manifests_from_section(engine_manifest().as_bytes()).unwrap();
    assert!(m[0].kind.is_foundation() && m[0].kind.is_extension());
    assert_eq!(m[0].provides.len(), 2);
}
