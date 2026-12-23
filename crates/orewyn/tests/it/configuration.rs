//! Configuration: what a client sees between login and play.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use orewyn_testclient::protocol::BoundedString;
use orewyn_testclient::protocol::generated::types::KnownPack;
use orewyn_testclient::{LoginOutcome, TestClient};

async fn logged_in(instance: &orewyn::Instance) -> TestClient {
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
