//! `prevent-proxy-connections`: a login from another address than the one the
//! player joined Mojang from.

use crate::common;

use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::{LoginOutcome, StubSessionService, TestClient};
use serde_json::json;
use std::net::IpAddr;

/// The login of a player who joined Mojang from `joined`, to an instance with
/// `extra` in its config. The player connects from 127.0.0.1.
async fn login(extra: &str, joined: &str) -> LoginOutcome {
    let stub = StubSessionService::start().await.unwrap();
    let toml = format!(
        "services-discovery-url = {:?}\n{extra}",
        stub.discovery_url()
    );
    let instance = common::start(&toml).await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let joined: IpAddr = joined.parse().unwrap();
    let outcome = client
        .login("Alex", |name, server_id| {
            stub.join_from(name, server_id, Uuid::from_u128(1), joined);
        })
        .await
        .unwrap();
    instance.shutdown().await;
    outcome
}

#[tokio::test]
async fn another_address_than_mojang_saw_is_refused_only_with_the_key_on() {
    const ON: &str = "prevent-proxy-connections = true";
    let LoginOutcome::Disconnected(reason) = login(ON, "192.0.2.7").await else {
        panic!("a login from another address finished");
    };
    assert_eq!(
        reason,
        json!({ "translate": "multiplayer.disconnect.unverified_username" })
    );
    for (extra, joined) in [(ON, "127.0.0.1"), ("", "192.0.2.7")] {
        let outcome = login(extra, joined).await;
        assert!(
            matches!(outcome, LoginOutcome::Finished(_)),
            "{extra:?} {joined}: {outcome:?}"
        );
    }
}
