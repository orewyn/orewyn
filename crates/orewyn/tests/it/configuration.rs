//! Configuration: what a client sees between login and play, the server links
//! and the code of conduct among it.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use orewyn::tools::testclient::protocol::BoundedString;
use orewyn::tools::testclient::protocol::generated::types::{KnownLinkType, KnownPack};
use orewyn::tools::testclient::protocol::{Either, TextComponent};
use orewyn::tools::testclient::{Configured, LoginOutcome, TestClient};

async fn logged_in(instance: &orewyn::instance::Instance) -> TestClient {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login("Steve", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    client
}

#[tokio::test]
async fn configuration_sends_brand_packs_registries_and_tags() {
    let instance = common::start("online-mode = false").await;
    let mut client = logged_in(&instance).await;
    let seen = client.configure(None).await.unwrap();
    assert_eq!(seen.disconnected, None);
    assert_eq!(seen.brand.as_deref(), Some("orewyn"));
    assert_eq!(seen.offered_packs.len(), 1);
    assert_eq!(seen.offered_packs[0].id.as_str(), "core");
    // Every synchronized registry of the release, in vanilla order.
    assert_eq!(seen.registries.len(), 34);
    assert_eq!(seen.registries[0].0, "minecraft:worldgen/biome");
    assert!(
        seen.registries
            .iter()
            .any(|(n, c)| n == "minecraft:dimension_type" && *c >= 1)
    );
    assert!(seen.tag_registries > 0);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_without_the_core_pack_is_told_why() {
    let instance = common::start("online-mode = false").await;
    let mut client = logged_in(&instance).await;
    let other = KnownPack {
        namespace: BoundedString::truncated("minecraft"),
        id: BoundedString::truncated("core"),
        version: BoundedString::truncated("1.0"),
    };
    let seen = client.configure(Some(vec![other])).await.unwrap();
    let reason = seen.disconnected.unwrap();
    assert!(reason.contains("vanilla data"), "{reason}");
    instance.shutdown().await;
}

/// An instance that asks players to accept a code of conduct in German and
/// English, with `extra` keys on top.
async fn with_conduct(extra: &str) -> (orewyn::instance::Instance, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("en_us.txt"), "Be \u{a7}ckind.").unwrap();
    std::fs::write(dir.path().join("de_de.txt"), "Sei nett.").unwrap();
    let path = dir.path().to_str().unwrap();
    let toml = format!(
        "online-mode = false\njoin.enable-code-of-conduct = true\njoin.code-of-conduct-dir = {path:?}\n{extra}"
    );
    (common::start(&toml).await, dir)
}

#[tokio::test]
async fn a_client_gets_the_code_of_conduct_in_its_language() {
    let (instance, _dir) = with_conduct("").await;
    for (locale, text) in [("de_de", "Sei nett."), ("fr_fr", "Be kind.")] {
        let mut client = logged_in(&instance).await;
        client.hello.locale = locale.to_owned();
        let seen = client.configure(None).await.unwrap();
        assert_eq!(seen.code_of_conduct.as_deref(), Some(text));
        assert_eq!(seen.disconnected, None);
        client.join().await.unwrap();
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_is_not_let_in_until_it_accepts() {
    // Reading takes longer than the time to reach play, which does not count it.
    let (instance, _dir) = with_conduct(
        "keep-alive-interval-ms = 200\nlogin-timeout-ms = 1000\npre-play-timeout-ms = 1000",
    )
    .await;
    let mut client = logged_in(&instance).await;
    client.hello.accepts_code_of_conduct = false;
    let mut seen = Configured::default();
    let reading = client.read_configuration(None, &mut seen);
    client_waits(reading).await;
    assert!(seen.code_of_conduct.is_some());
    assert!(seen.keep_alives >= 3, "{}", seen.keep_alives);
    client.accept_code_of_conduct().await.unwrap();
    client.read_configuration(None, &mut seen).await.unwrap();
    assert_eq!(seen.disconnected, None);
    client.join().await.unwrap();
    instance.shutdown().await;
}

/// Expects configuration to still be running after two seconds.
async fn client_waits(
    reading: impl Future<Output = Result<(), orewyn::tools::testclient::ClientError>>,
) {
    let ended = tokio::time::timeout(Duration::from_secs(2), reading).await;
    assert!(ended.is_err(), "configuration ended: {ended:?}");
}

#[tokio::test]
async fn a_player_banned_while_reading_is_not_let_in() {
    let files = tempfile::tempdir().unwrap();
    let banned = files.path().join("banned-players.json");
    let banned_path = banned.to_str().unwrap();
    let (instance, _dir) = with_conduct(&format!("banned-players-file = {banned_path:?}")).await;
    let mut client = logged_in(&instance).await;
    client.hello.accepts_code_of_conduct = false;
    let mut seen = Configured::default();
    client_waits(client.read_configuration(None, &mut seen)).await;
    instance.command("ban Steve");
    while !std::fs::read_to_string(&banned).is_ok_and(|t| t.contains("Steve")) {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    client.accept_code_of_conduct().await.unwrap();
    client.read_configuration(None, &mut seen).await.unwrap();
    assert!(seen.disconnected.is_some(), "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_that_never_accepts_is_disconnected() {
    let (instance, _dir) = with_conduct("join.code-of-conduct-timeout-ms = 500").await;
    let mut client = logged_in(&instance).await;
    client.hello.accepts_code_of_conduct = false;
    let seen = client.configure(None).await.unwrap();
    assert!(seen.disconnected.is_some(), "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_server_links_arrive_in_configuration() {
    let instance = common::start(
        "online-mode = false\njoin.server-links = { bug-report = \"https://example.com/bugs\", \"Our Discord\" = \"https://example.com/d\" }",
    )
    .await;
    let mut client = logged_in(&instance).await;
    let seen = client.configure(None).await.unwrap();
    let links: Vec<_> = seen
        .links
        .iter()
        .map(|l| (l.label.clone(), l.url.as_str()))
        .collect();
    assert_eq!(
        links,
        [
            (
                Either::Right(TextComponent::plain("Our Discord")),
                "https://example.com/d"
            ),
            (
                Either::Left(KnownLinkType::BugReport),
                "https://example.com/bugs"
            ),
        ]
    );
    instance.shutdown().await;
}
