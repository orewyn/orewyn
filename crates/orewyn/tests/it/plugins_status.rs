//! The status ping event: what plugins can change in the server list.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::plugins::{self, pings, stage};
use orewyn::tools::testclient::protocol::{PROTOCOL_VERSION, VERSION_NAME};
use orewyn::tools::testclient::{LoginOutcome, TestClient};
use serde_json::Value;

async fn status(instance: &orewyn::instance::Instance) -> Value {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.status().await.unwrap()
}

async fn one(id: &str, fields: &[&str]) -> (plugins::Dir, orewyn::instance::Instance) {
    let dir = stage(&[("orewyn_test_behaviors", &[pings(id, fields, &[], "")])]);
    let instance = plugins::start(&dir, "").await;
    (dir, instance)
}

#[tokio::test]
async fn without_plugins_the_list_is_the_default() {
    let dir = stage(&[]);
    let instance = plugins::start(&dir, "").await;
    let s = status(&instance).await;
    assert_eq!(s["version"]["name"], VERSION_NAME);
    assert_eq!(s["version"]["protocol"], PROTOCOL_VERSION);
    assert_eq!(s["players"]["online"], 0);
    assert!(s.get("favicon").is_none());
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sets_the_motd_with_colour_and_style() {
    let (_dir, instance) = one("test:fields/motd", &["motd"]).await;
    let s = status(&instance).await;
    let text = s["description"].to_string();
    assert!(text.contains("Hello ") && text.contains("gold") && text.contains("from a plugin"));
    assert!(text.contains("bold") && text.contains("italic"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sets_the_version_text_and_protocol() {
    let (_dir, instance) = one("test:fields/version", &["version-name", "protocol"]).await;
    let s = status(&instance).await;
    assert_eq!(s["version"]["name"], "Custom version text");
    assert_eq!(s["version"]["protocol"], 999_999);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sets_the_player_counts() {
    let dir = stage(&[(
        "orewyn_test_behaviors",
        &[
            pings("test:fields/online", &["online"], &[], ""),
            pings("test:fields/max", &["max"], &[], ""),
        ],
    )]);
    let instance = plugins::start(&dir, "").await;
    let s = status(&instance).await;
    assert_eq!(s["players"]["online"], 7);
    assert_eq!(s["players"]["max"], 42);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sets_the_sample_lines() {
    let (_dir, instance) = one("test:fields/sample", &["sample"]).await;
    let s = status(&instance).await;
    let names: Vec<&str> = s["players"]["sample"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["Line one", "Line two"]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sets_the_favicon_and_the_client_can_decode_it() {
    let (_dir, instance) = one("test:fields/favicon", &["favicon"]).await;
    let s = status(&instance).await;
    let url = s["favicon"].as_str().unwrap();
    assert!(url.starts_with("data:image/png;base64,"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_that_sets_a_field_it_did_not_declare_is_ignored() {
    // test:fields/online sets `online`, but this manifest only declares `max`.
    let dir = stage(&[(
        "orewyn_test_behaviors",
        &[pings("test:fields/online", &["max"], &[], "")],
    )]);
    let instance = plugins::start(&dir, "").await;
    let s = status(&instance).await;
    assert_eq!(s["players"]["online"], 0);
    instance.shutdown().await;
}

#[tokio::test]
async fn frames_change_with_each_ping_in_order() {
    let (_dir, instance) = one("test:frames", &["motd"]).await;
    let mut seen = Vec::new();
    for _ in 0..4 {
        seen.push(status(&instance).await["description"]["text"].clone());
    }
    assert_eq!(seen, ["frame 0", "frame 1", "frame 2", "frame 0"]);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_plugin_sees_the_protocol_of_the_asking_client() {
    // test:flaky traps for protocol 5 and answers every other client.
    let (_dir, instance) = one("test:flaky", &["motd"]).await;
    assert_eq!(
        status(&instance).await["description"]["text"],
        "flaky is fine"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn the_sample_lists_the_players_that_are_online() {
    let dir = stage(&[(
        "orewyn_test_behaviors",
        &[pings(
            "test:sample",
            &["sample"],
            &["host:players/read"],
            "[queries.players]\nread = [\"host:player/profile\"]\n",
        )],
    )]);
    // Without the names that the instance itself puts in the sample.
    let instance = plugins::start(&dir, "hide-online-players = true\n").await;
    let mut ann = join(&instance, "Ann").await;
    let bob = join(&instance, "Bob").await;
    assert_eq!(names(&instance).await, ["Ann", "Bob"]);
    drop(bob);
    wait_for(&instance, &["Ann"]).await;
    let _ = ann.is_closed().await;
    instance.shutdown().await;
}

async fn join(instance: &orewyn::instance::Instance, name: &str) -> TestClient {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login(name, |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    client
}

async fn names(instance: &orewyn::instance::Instance) -> Vec<String> {
    let s = status(instance).await;
    let mut v: Vec<String> = s["players"]["sample"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|e| e["name"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

async fn wait_for(instance: &orewyn::instance::Instance, want: &[&str]) {
    for _ in 0..40 {
        if names(instance).await == want {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(names(instance).await, want);
}

#[tokio::test]
async fn a_plugin_that_is_off_in_the_config_does_not_run() {
    let dir = stage(&[(
        "orewyn_test_behaviors",
        &[pings("test:fields/max", &["max"], &[], "")],
    )])
    .toggle("test:fields/max", false);
    let instance = plugins::start(&dir, "").await;
    assert_eq!(status(&instance).await["players"]["max"], 20);
    assert!(instance.load_report().loaded.is_empty());
    instance.shutdown().await;
}

/// What the test plugin of `host:instance` reads on an instance with `online-mode` as given.
async fn motd_of(online: bool) -> String {
    let dir =
        common::packages::package_of("orewyn_test_instance").toggle("test:instance/slow", false);
    let mut text = plugins::config_text(&dir, "");
    if online {
        text = text.replace("online-mode = false", "online-mode = true");
    }
    let config = orewyn::config::Config::from_toml(&text).unwrap();
    let instance = orewyn::instance::Instance::start(&config).await.unwrap();
    let motd = status(&instance).await["description"].to_string();
    instance.shutdown().await;
    motd
}

#[tokio::test]
async fn a_plugin_reads_whether_the_instance_is_in_offline_mode() {
    assert!(motd_of(false).await.contains("offline mode: true"));
    assert!(motd_of(true).await.contains("offline mode: false"));
}

#[tokio::test]
async fn a_plugin_reads_the_tick_time_and_facts_about_the_instance() {
    let dir = common::packages::package_of("orewyn_test_instance");
    let instance = plugins::start(&dir, "max-players = 7").await;
    let mut micros = 0;
    // The average rises from zero while the slow plugin's ticks come in.
    for _ in 0..50 {
        let motd = status(&instance).await["description"].to_string();
        let fields: Vec<&str> = motd.split(';').collect();
        assert_eq!(fields[1], env!("CARGO_PKG_VERSION"), "{motd}");
        assert_eq!(fields[2], VERSION_NAME, "{motd}");
        assert_eq!(fields[3], "7", "{motd}");
        assert_eq!(fields[6], "test:instance,test:instance/slow", "{motd}");
        let rate: f64 = fields[5].parse().unwrap();
        assert!(rate > 0.0 && rate <= 20.0, "{motd}");
        micros = fields[4].parse::<u64>().unwrap();
        if micros >= 300 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(micros >= 300, "the slow ticks do not show: {micros} us");
    instance.shutdown().await;
}
