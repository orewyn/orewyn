//! Which plugins start: toggles, approvals, shared components, conflicts.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod common;

use std::time::Duration;

use common::plugins::{self, Dir, manifest, pings, stage};
use loam_testclient::{LoginOutcome, TestClient};

const PROFILES: &str = "[queries.players]\nread = [\"host:player/profile\"]\n";
const LOG: &str = "[permissions]\nrequest = [\"host:log/write\", \"host:players/read\"]\n";

async fn motd(instance: &loam_server::Instance) -> String {
    let mut c = TestClient::connect(instance.local_addr()).await.unwrap();
    c.status().await.unwrap()["description"]["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn max(instance: &loam_server::Instance) -> i64 {
    let mut c = TestClient::connect(instance.local_addr()).await.unwrap();
    c.status().await.unwrap()["players"]["max"]
        .as_i64()
        .unwrap()
}

async fn online(instance: &loam_server::Instance) -> i64 {
    let mut c = TestClient::connect(instance.local_addr()).await.unwrap();
    c.status().await.unwrap()["players"]["online"]
        .as_i64()
        .unwrap()
}

async fn join(instance: &loam_server::Instance) -> TestClient {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login("Ann", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    client
}

fn shared_a() -> String {
    manifest(
        "test:shared/a",
        &format!(
            "{LOG}[components]\n\"test:greeting\" = {{ size = 16 }}\n\
             [queries.players]\nread = [\"host:player/profile\"]\nwrite = [\"test:greeting\"]\n"
        ),
    )
}

fn shared_b(id: &str, query: &str) -> String {
    manifest(
        id,
        &format!(
            "[permissions]\nrequest = [\"host:log/write\", \"host:players/read\"]\n{query}\n\
             [events.\"loam:status/ping\"]\nsets = [\"motd\"]\n"
        ),
    )
}

#[tokio::test]
async fn a_component_written_by_one_plugin_is_read_by_another() {
    let dir = stage(&[(
        "loam_test_behaviors",
        &[
            shared_a(),
            shared_b(
                "test:shared/b",
                "[queries.players]\nread = [\"test:greeting\"]\n",
            ),
        ],
    )]);
    let instance = plugins::start(&dir, "").await;
    let _player = join(&instance).await;
    for _ in 0..50 {
        if motd(&instance).await == "hi Ann" {
            instance.shutdown().await;
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!(
        "plugin B never saw plugin A's component: `{}`",
        motd(&instance).await
    );
}

#[tokio::test]
async fn a_plugin_that_reads_more_than_its_manifest_declares_does_not_load() {
    let dir = stage(&[(
        "loam_test_behaviors",
        &[shared_a(), shared_b("test:shared/b-undeclared", PROFILES)],
    )]);
    let instance = plugins::start(&dir, "").await;
    let off = &instance.load_report().disabled;
    assert!(
        off.iter()
            .any(|(id, why)| id == "test:shared/b-undeclared" && why.contains("test:greeting")),
        "{off:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn two_plugins_that_set_the_same_field_stop_the_instance() {
    let dir = stage(&[(
        "loam_test_behaviors",
        &[
            pings("test:fields/motd", &["motd"], &[], ""),
            pings("test:frames", &["motd"], &[], ""),
        ],
    )]);
    let why = match plugins::try_start(&dir, "", Vec::new()).await {
        Ok(_) => panic!("should not start"),
        Err(e) => format!("{e:#}"),
    };
    assert!(
        why.contains("test:fields/motd") && why.contains("test:frames") && why.contains("motd"),
        "{why}"
    );
}

#[tokio::test]
async fn a_parent_toggle_turns_children_off_and_a_child_can_turn_itself_on() {
    let dir = stage(&[(
        "loam_test_behaviors",
        &[
            pings("test:fields/max", &["max"], &[], ""),
            pings("test:fields/online", &["online"], &[], ""),
        ],
    )])
    .toggle("test:fields", false)
    .toggle("test:fields/max", true);
    let instance = plugins::start(&dir, "").await;
    assert_eq!(max(&instance).await, 42);
    assert_eq!(online(&instance).await, 0, "the other child stays off");
    let report = instance.load_report().clone();
    assert_eq!(report.loaded, ["test:fields/max"]);
    assert_eq!(report.disabled.len(), 1);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_permission_the_admin_did_not_approve_keeps_the_plugin_off() {
    let dir = stage(&[(
        "loam_test_behaviors",
        &[pings(
            "test:sample",
            &["sample"],
            &["host:players/read"],
            PROFILES,
        )],
    )])
    .withhold("test:sample", "host:players/read");
    common::logs::capture();
    let instance = plugins::start(&dir, "").await;
    let off = &instance.load_report().disabled;
    assert!(off[0].1.contains("host:players/read"), "{off:?}");
    assert!(common::logs::has_line(&[
        "test:sample",
        "host:players/read",
        "stays off"
    ]));
    instance.shutdown().await;
}

#[tokio::test]
async fn an_import_the_manifest_does_not_ask_for_fails_to_link() {
    let no_log = manifest(
        "test:logger",
        "[events.\"loam:status/ping\"]\nsets = [\"motd\"]\n",
    );
    let dir = stage(&[("loam_test_behaviors", &[no_log])]);
    common::logs::capture();
    let instance = plugins::start(&dir, "").await;
    assert!(common::logs::has_line(&[
        "test:logger",
        "did not start",
        "host:log/write"
    ]));
    let off = &instance.load_report().disabled;
    assert_eq!(off.len(), 1, "{off:?}");
    assert!(off[0].1.contains("host:log/write"), "{off:?}");
    assert!(instance.load_report().loaded.is_empty());
    assert_eq!(motd(&instance).await, "A Loam server");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_approved_logging_plugin_runs() {
    let dir: Dir = stage(&[(
        "loam_test_behaviors",
        &[pings("test:logger", &["motd"], &[], "")],
    )]);
    let instance = plugins::start(&dir, "").await;
    assert_eq!(motd(&instance).await, "logged");
    instance.shutdown().await;
}
