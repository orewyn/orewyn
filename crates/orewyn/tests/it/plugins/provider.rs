//! A plugin that provides contracts, hears events and claims a block, and the rules for
//! native plugins.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::logs;
use common::plugins::{self, Dir};
use common::provider::{CALLER, ENGINE, dir, with_caller};
use orewyn::kernel::PluginInstance;
use orewyn::plugin::host::{Idle, NativeContext, NativePlugin};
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

async fn refused(dir: &Dir, natives: Vec<Box<dyn NativePlugin>>) -> String {
    match plugins::try_start(dir, "", natives).await {
        Ok(_) => panic!("the start should have been refused"),
        Err(e) => format!("{e:#}"),
    }
}

/// A native plugin with a given manifest, for the rules that the host checks.
struct Native(&'static str);

impl NativePlugin for Native {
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
async fn one_plugin_provides_hears_and_claims_and_a_kind_key_only_warns() {
    logs::capture();
    let dir = dir(|m| {
        let claim = "[permissions]\nrequest = [\"host:blocks/behaviour\"]\n\
                     [blocks]\n\"minecraft:wheat\" = [\"random-tick\"]\n\
                     [provides]";
        m.replace("id = \"acme:ff\"", "id = \"acme:ff\"\nkind = \"extension\"")
            .replacen("[provides]", claim, 1)
    });
    let instance = plugins::start(&dir, "").await;
    let _player = join(&instance).await;
    wait_for(&instance, "speed 4, boosted 7, stand yes").await;
    assert!(instance.load_report().disabled.is_empty());
    assert!(logs::has_line(&["the manifest has the key `kind`", ENGINE]));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_native_plugin_that_subscribes_to_an_event_is_refused() {
    let dir = dir(|m| m).toggle(ENGINE, false);
    let hears = "id = \"test:native-hears\"\nversion = \"1.0.0\"\n\
                 [events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n";
    let why = refused(&dir, vec![Box::new(Native(hears))]).await;
    assert!(
        why.contains("test:native-hears") && why.contains("cannot hear events"),
        "{why}"
    );
}

#[tokio::test]
async fn two_providers_of_the_exclusive_engine_contract_stop_the_start_and_both_are_named() {
    let dir = dir(|m| m);
    let other = "id = \"test:native-motion\"\nversion = \"1.0.0\"\n\
                 [provides]\n\"test:engine-motion/api\" = \"1.0.0\"\n";
    let why = refused(&dir, vec![Box::new(Native(other))]).await;
    assert!(
        why.contains(ENGINE)
            && why.contains("test:native-motion")
            && why.contains("test:engine-motion/api"),
        "{why}"
    );
}
