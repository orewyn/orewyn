//! World scope: contract routing, refusals and world selection.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{self, stage, world};
use common::worlds::{BOTH_WORLDS, TWO_WORLDS, join, message, respawn, seen};
use orewyn::tools::testclient::TestClient;

const ARENA: (f64, f64, f64) = (0.5, 100.0, 0.5);
const API: &str = "\"test:world-api/api\" = ";

fn provider(id: &str) -> String {
    world(
        id,
        "extension",
        &["world"],
        &format!("[provides]\n{API}\"1.0.0\""),
    )
}

fn caller(id: &str) -> String {
    world(id, "extension", &[], &format!("[requires]\n{API}\"^1\""))
}

fn api_dir(provider_worlds: &str) -> plugins::Dir {
    stage(&[
        (
            "orewyn_test_world_api_provider",
            &[provider("test:api-provider")],
        ),
        ("orewyn_test_world_api_caller", &[caller("test:api-caller")]),
        (
            "orewyn_test_worlds",
            &[world("test:world-mover2-arena", "extension", &[], "")],
        ),
    ])
    .set(
        "test:api-provider",
        &format!("scope = \"world\"\nworlds = {provider_worlds}"),
    )
    .set("test:api-caller", BOTH_WORLDS)
}

#[tokio::test]
async fn a_decide_call_cannot_call_a_function_that_is_not_read_only() {
    let ping = "[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n";
    let decider = world(
        "test:api-caller",
        "extension",
        &[],
        &format!("{ping}[requires]\n{API}\"^1\""),
    );
    let dir = stage(&[
        (
            "orewyn_test_world_api_provider",
            &[provider("test:api-provider")],
        ),
        ("orewyn_test_world_api_caller", &[decider]),
    ]);
    let instance = plugins::start(&dir, "").await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let status = client.status().await.unwrap();
    let motd = status["description"]["text"].as_str().unwrap();
    for call in ["test:world-api/api.where-is", "host:players/message.send"] {
        let refusal = format!("{call} is not read-only; a decide handler cannot call it");
        assert!(motd.contains(&refusal), "{motd}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_call_to_a_world_scope_provider_goes_to_the_copy_of_the_players_world() {
    let dir = api_dir("[\"orewyn:lobby\", \"orewyn:arena\"]");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(
        seen(&mut ann, 500).await,
        [message("api answers from orewyn:lobby")]
    );
    let (mut bob, _) = join(&instance, "Bob").await;
    assert_eq!(
        seen(&mut bob, 800).await,
        [
            message("api answers from orewyn:lobby"),
            respawn("orewyn:arena", ARENA),
            message("api answers from orewyn:arena"),
        ]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_call_where_the_provider_is_not_enabled_is_unavailable_in_this_world() {
    let dir = api_dir("[\"orewyn:lobby\"]");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(
        seen(&mut ann, 500).await,
        [message("api answers from orewyn:lobby")]
    );
    let (mut bob, _) = join(&instance, "Bob").await;
    assert_eq!(
        seen(&mut bob, 800).await,
        [
            message("api answers from orewyn:lobby"),
            respawn("orewyn:arena", ARENA),
            message("api failed: unavailable in this world"),
        ]
    );
    instance.shutdown().await;
}

async fn refusal(manifests: &[String], set: &[(&str, &str)]) -> String {
    let mut dir = stage(&[("orewyn_test_worlds", manifests)]);
    for (id, lines) in set {
        dir = dir.set(id, lines);
    }
    match plugins::try_start(&dir, TWO_WORLDS, Vec::new()).await {
        Ok(_) => panic!("the start should have been refused"),
        Err(e) => format!("{e:#}"),
    }
}

#[tokio::test]
async fn an_unroutable_provider_cannot_run_at_world_scope() {
    let dir = stage(&[(
        "orewyn_test_unroutable",
        &[world(
            "test:unroutable",
            "extension",
            &["world"],
            "[provides]\n\"test:unroutable/api\" = \"1.0.0\"",
        )],
    )])
    .set("test:unroutable", "scope = \"world\"");
    let why = match plugins::try_start(&dir, TWO_WORLDS, Vec::new()).await {
        Ok(_) => panic!("the start should have been refused"),
        Err(e) => format!("{e:#}"),
    };
    assert!(
        why.contains("test:unroutable") && why.contains("ping"),
        "{why}"
    );
}

#[tokio::test]
async fn scope_refusals_name_the_plugin_and_the_reason() {
    let ext =
        |safe: &[&str], extra: &str| vec![world("test:world-counter", "extension", safe, extra)];
    let undeclared = refusal(
        &ext(&["instance"], ""),
        &[("test:world-counter", "scope = \"world\"")],
    )
    .await;
    assert!(
        undeclared.contains("test:world-counter") && undeclared.contains("declares only: instance"),
        "{undeclared}"
    );
    let region = refusal(
        &ext(&["world"], ""),
        &[("test:world-counter", "scope = \"region\"")],
    )
    .await;
    assert!(region.contains("declares only: world"), "{region}");
    let ping = "[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]";
    let status = refusal(
        &ext(&["world"], ping),
        &[("test:world-counter", "scope = \"world\"")],
    )
    .await;
    assert!(status.contains("orewyn:status/ping"), "{status}");
    let nothing = refusal(
        &ext(&["world"], ""),
        &[("test:world-counter", "worlds = [\"orewyn:nowhere\"]")],
    )
    .await;
    assert!(
        nothing.contains("test:world-counter") && nothing.contains("orewyn:nowhere"),
        "{nothing}"
    );
}

#[tokio::test]
async fn an_extension_acts_where_the_admin_lists_and_in_the_default_world_otherwise() {
    let seen_by = |id: &'static str, kind: &'static str, set: &'static str| async move {
        let mut dir = stage(&[(
            "orewyn_test_worlds",
            &[
                world("test:world-counter", "extension", &["world"], "")
                    .replace("test:world-counter", id)
                    .replace("extension", kind),
                world("test:world-mover2-arena", "extension", &[], ""),
            ],
        )]);
        if !set.is_empty() {
            dir = dir.set(id, set);
        }
        let instance = plugins::start(&dir, TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let a = seen(&mut ann, 500).await;
        let (mut bob, _) = join(&instance, "Bob").await;
        let b = seen(&mut bob, 700).await;
        instance.shutdown().await;
        (a, b)
    };
    // The arena only: nothing in the lobby.
    let (a, b) = seen_by(
        "test:world-counter",
        "extension",
        "worlds = [\"orewyn:arena\"]",
    )
    .await;
    assert!(a.is_empty(), "{a:?}");
    assert_eq!(
        b,
        [
            respawn("orewyn:arena", ARENA),
            message("1 players have entered orewyn:arena")
        ]
    );
    // No `worlds`: the default world only.
    let (a, b) = seen_by("test:world-counter", "extension", "").await;
    assert_eq!(a, [message("1 players have entered orewyn:lobby")]);
    assert_eq!(
        b,
        [
            message("2 players have entered orewyn:lobby"),
            respawn("orewyn:arena", ARENA)
        ]
    );
    // A foundation with no `worlds` acts in every world: `placement::tests` and
    // `orewyn-plugin`'s scope tests check it, since a test plugin cannot be a foundation
    // without providing an engine contract.
}
