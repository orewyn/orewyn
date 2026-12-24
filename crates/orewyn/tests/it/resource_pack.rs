//! The resource pack of the config, as a client sees it in configuration.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::TextComponent;
use orewyn::tools::testclient::protocol::generated::types::ResourcePackAction;
use orewyn::tools::testclient::{Configured, LoginOutcome, TestClient};

const URL: &str = "https://example.com/pack.zip";
const SHA1: &str = "da39a3ee5e6b4b0d3255bfef95601890afd80709";
/// Java's `UUID.nameUUIDFromBytes` of [`URL`].
const ID: &str = "50227fe1-89d1-393b-8884-7d487e29fa5a";

/// An instance that offers the pack, with `extra` keys in its table.
async fn offering(extra: &str) -> Instance {
    common::start(&format!(
        "online-mode = false\nkeep-alive-interval-ms = 100\n[join.resource-pack]\nurl = \"{URL}\"\nsha1 = \"{SHA1}\"\n{extra}"
    ))
    .await
}

/// A client that gives `answers` about the pack, after configuration.
async fn configured(
    instance: &Instance,
    answers: &[ResourcePackAction],
) -> (TestClient, Configured) {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login("Steve", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    client.hello.resource_pack_answers = answers.to_vec();
    let seen = client.configure(None).await.unwrap();
    (client, seen)
}

#[tokio::test]
async fn a_client_is_offered_the_pack_and_joins_once_it_has_loaded_it() {
    let instance = offering("prompt = \"Our blocks\"").await;
    let loads = [
        ResourcePackAction::Accepted,
        ResourcePackAction::Downloaded,
        ResourcePackAction::SuccessfullyLoaded,
    ];
    let (mut client, seen) = configured(&instance, &loads).await;
    let pack = seen.resource_pack.unwrap();
    assert_eq!(pack.url.as_str(), URL);
    assert_eq!(pack.hash.as_str(), SHA1);
    assert_eq!(pack.id.to_string(), ID);
    assert!(!pack.required);
    assert_eq!(pack.prompt, Some(TextComponent::plain("Our blocks")));
    assert_eq!(seen.disconnected, None);
    client.join().await.unwrap();
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_declines_an_optional_pack_joins() {
    let id = "12345678-1234-1234-1234-123456789abc";
    let instance = offering(&format!("id = \"{id}\"")).await;
    let (mut client, seen) = configured(&instance, &[ResourcePackAction::Declined]).await;
    assert_eq!(seen.resource_pack.unwrap().id.to_string(), id);
    assert_eq!(seen.disconnected, None);
    client.join().await.unwrap();
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_declines_a_required_pack_is_disconnected() {
    let instance = offering("required = true").await;
    let (_client, seen) = configured(&instance, &[ResourcePackAction::Declined]).await;
    assert!(seen.resource_pack.unwrap().required);
    assert!(seen.disconnected.is_some(), "{:?}", seen.disconnected);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_is_not_let_in_while_it_downloads() {
    // The download takes longer than the time to reach play, which does not count it.
    let instance = common::start(&format!(
        "online-mode = false\nkeep-alive-interval-ms = 100\nlogin-timeout-ms = 1000\npre-play-timeout-ms = 1000\n[join.resource-pack]\nurl = \"{URL}\"\nsha1 = \"{SHA1}\""
    ))
    .await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.login("Steve", |_, _| {}).await.unwrap();
    client.hello.resource_pack_answers = vec![ResourcePackAction::Accepted];
    let mut seen = Configured::default();
    // `configure` sends the client's hello, then waits on the silent download.
    let ended = tokio::time::timeout(Duration::from_secs(2), client.configure(None)).await;
    assert!(ended.is_err(), "configuration ended: {ended:?}");
    client
        .answer_resource_pack(ID.parse().unwrap(), ResourcePackAction::SuccessfullyLoaded)
        .await
        .unwrap();
    client.read_configuration(None, &mut seen).await.unwrap();
    assert_eq!(seen.disconnected, None);
    client.join().await.unwrap();
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_that_never_answers_is_disconnected() {
    let instance = offering("timeout-ms = 500").await;
    let (_client, seen) = configured(&instance, &[]).await;
    assert!(seen.disconnected.is_some());
    instance.shutdown().await;
}
