//! Contracts between plugins: a caller cannot tell a native provider from a
//! WebAssembly one, and a missing optional provider is an error value, not a crash.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod common;

use std::time::Duration;

use common::natives::NativeGreeter;
use common::plugins::{self, Dir, manifest, stage};
use loam_testclient::{LoginOutcome, TestClient};

const CONSUMER: &str = "[permissions]\nrequest = [\"host:log/write\", \"host:players/read\"]\n\
    [queries.players]\nread = [\"host:player/profile\"]\n\
    [events.\"loam:status/ping\"]\nsets = [\"motd\"]\n";

fn consumer(link: &str) -> String {
    manifest("test:consumer", &format!("{link}{CONSUMER}"))
}

const REQUIRES: &str = "[requires]\n\"test:greeter/api\" = \"^1\"\n";
const OPTIONAL: &str = "[optional]\n\"test:greeter/api\" = \"^1\"\n";

fn provider() -> String {
    "id = \"test:wasm-greeter\"\nversion = \"1.0.0\"\nkind = \"foundation\"\n\
     [permissions]\nrequest = [\"host:log/write\"]\n[provides]\n\"test:greeter/api\" = \"1.0.0\"\n"
        .to_owned()
}

async fn motd(instance: &loam_server::Instance) -> String {
    let mut c = TestClient::connect(instance.local_addr()).await.unwrap();
    c.status().await.unwrap()["description"]["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn wait_for(instance: &loam_server::Instance, part: &str) -> String {
    let mut last = String::new();
    for _ in 0..50 {
        last = motd(instance).await;
        if last.contains(part) {
            return last;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the MOTD never had `{part}`; last was `{last}`");
}

async fn join(instance: &loam_server::Instance) -> TestClient {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login("Ann", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    client
}

fn consumer_package() -> (&'static str, Vec<String>) {
    ("loam_test_greeter_consumer", vec![consumer(REQUIRES)])
}

/// The same assertions for either provider.
async fn caller_gets_a_greeting(instance: &loam_server::Instance, provider: &str) {
    let _player = join(instance).await;
    let line = wait_for(instance, provider).await;
    assert!(line.starts_with("hello, player "), "{line}");
}

#[tokio::test]
async fn a_caller_uses_a_webassembly_provider() {
    let (c, cm) = consumer_package();
    let dir = stage(&[(c, &cm), ("loam_test_greeter_provider", &[provider()])]);
    let instance = plugins::start(&dir, "").await;
    caller_gets_a_greeting(&instance, "(from wasm)").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_same_caller_uses_a_native_provider() {
    let (c, cm) = consumer_package();
    let dir = stage(&[(c, &cm)]);
    let natives: Vec<Box<dyn loam_host::NativeFoundation>> =
        vec![Box::new(NativeGreeter("test:native-greeter"))];
    let instance = plugins::start_with(&dir, "", natives).await;
    caller_gets_a_greeting(&instance, "(native)").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_optional_provider_that_is_off_gives_the_caller_an_error_value() {
    let (c, _) = consumer_package();
    let dir = stage(&[(c, &[consumer(OPTIONAL)])]);
    let instance = plugins::start(&dir, "").await;
    let _player = join(&instance).await;
    wait_for(&instance, "fallback: no greeter").await;
    instance.shutdown().await;
}

async fn refused(dir: &Dir, natives: Vec<Box<dyn loam_host::NativeFoundation>>) -> String {
    match plugins::try_start(dir, "", natives).await {
        Ok(_) => panic!("the instance should not start"),
        Err(e) => format!("{e:#}"),
    }
}

#[tokio::test]
async fn a_missing_required_contract_names_both_sides() {
    let (c, cm) = consumer_package();
    let dir = stage(&[(c, &cm)]);
    let why = refused(&dir, Vec::new()).await;
    assert!(
        why.contains("test:consumer") && why.contains("test:greeter/api"),
        "{why}"
    );
}

#[tokio::test]
async fn a_version_conflict_names_the_contract_and_both_versions() {
    let (c, _) = consumer_package();
    let dir = stage(&[
        (
            c,
            &[consumer("[requires]\n\"test:greeter/api\" = \"^2\"\n")],
        ),
        ("loam_test_greeter_provider", &[provider()]),
    ]);
    let why = refused(&dir, Vec::new()).await;
    assert!(
        why.contains("test:greeter/api") && why.contains("^2") && why.contains("1.0.0"),
        "{why}"
    );
}

#[tokio::test]
async fn two_providers_of_an_exclusive_contract_are_refused() {
    let dir = stage(&[("loam_test_greeter_provider", &[provider()])]);
    let natives: Vec<Box<dyn loam_host::NativeFoundation>> =
        vec![Box::new(NativeGreeter("test:native-greeter"))];
    let why = refused(&dir, natives).await;
    assert!(
        why.contains("test:wasm-greeter") && why.contains("test:native-greeter"),
        "{why}"
    );
}

#[tokio::test]
async fn a_plugin_that_provides_and_requires_the_same_contract_is_a_cycle() {
    let dir = stage(&[(
        "loam_test_greeter_provider",
        &[format!("{}{REQUIRES}", provider())],
    )]);
    let why = refused(&dir, Vec::new()).await;
    assert!(why.contains("test:wasm-greeter"), "{why}");
}
