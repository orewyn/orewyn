//! Helpers of the reload set tests: a consumer and a provider of a contract.

#![allow(dead_code, clippy::unwrap_used, reason = "tests fail loudly")]

use super::plugins::{manifest, stage};
use super::reload::{self, Running};
use orewyn::tools::testclient::{LoginOutcome, TestClient};

pub const CONSUMER_FILE: &str = "0-orewyn_test_greeter_consumer.wasm";
pub const PROVIDER_FILE: &str = "1-orewyn_test_greeter_provider.wasm";
pub const COUNTER_FILE: &str = "0-orewyn_test_reload_counter_v1.wasm";
pub const REQUESTS: &str = "[permissions]\nrequest = [\"host:log/write\", \"host:players/read\"]\n\
    [queries.players]\nread = [\"host:player/profile\"]\n\
    [events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n";

pub fn consumer(requires: &str) -> String {
    consumer_of("test:consumer", requires)
}

pub fn consumer_of(id: &str, requires: &str) -> String {
    manifest(id, &format!("{requires}{REQUESTS}"))
}

pub fn requires(version: &str) -> String {
    format!("[requires]\n\"test:greeter/api\" = \"{version}\"\n")
}

pub fn provider(version: &str) -> String {
    format!(
        "id = \"test:wasm-greeter\"\nversion = \"{version}\"\nkind = \"foundation\"\n\
         [permissions]\nrequest = [\"host:log/write\"]\n[provides]\n\"test:greeter/api\" = \"{version}\"\n"
    )
}

pub async fn pair(provides: &str, needs: &str) -> Running {
    super::logs::capture();
    let dir = stage(&[
        (
            "orewyn_test_greeter_consumer",
            &[consumer(&requires(needs))],
        ),
        ("orewyn_test_greeter_provider", &[provider(provides)]),
    ]);
    reload::start(dir, "").await
}

pub async fn join(run: &Running) -> TestClient {
    let mut client = TestClient::connect(run.instance.local_addr())
        .await
        .unwrap();
    let outcome = client.login("Ann", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    client
}

/// How many times a log line with all of the parts is there.
pub fn count(parts: &[&str]) -> usize {
    super::logs::lines()
        .iter()
        .filter(|l| parts.iter().all(|p| l.contains(p)))
        .count()
}
