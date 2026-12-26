//! Contract calls by world and refusals.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::plugins::{self, stage, world};
use common::worlds::{TWO_WORLDS, join, message, respawn, seen};
use orewyn::tools::testclient::TestClient;

const ARENA: (f64, f64, f64) = (0.5, 100.0, 0.5);
const API: &str = "\"test:world-api/api\" = ";

fn provider(id: &str) -> String {
    world(id, "extension", &format!("[provides]\n{API}\"1.0.0\""))
}

fn caller(id: &str) -> String {
    world(id, "extension", &format!("[requires]\n{API}\"^1\""))
}

fn api_dir() -> plugins::Dir {
    stage(&[
        (
            "orewyn_test_world_api_provider",
            &[provider("test:api-provider")],
        ),
        ("orewyn_test_world_api_caller", &[caller("test:api-caller")]),
        (
            "orewyn_test_worlds",
            &[world("test:world-mover2-arena", "extension", "")],
        ),
    ])
}

#[tokio::test]
async fn a_decide_call_cannot_call_a_function_that_is_not_read_only() {
    let ping = "[events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n";
    let decider = world(
        "test:api-caller",
        "extension",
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
async fn a_call_to_the_one_copy_of_a_provider_is_answered_for_each_world() {
    let dir = api_dir();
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
