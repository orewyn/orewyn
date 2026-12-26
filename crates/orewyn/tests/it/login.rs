//! Login: what a client sees in offline and online mode, and the refusals.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::Intent;
use orewyn::tools::testclient::protocol::{Uuid, VERSION_NAME};
use orewyn::tools::testclient::{LoginOutcome, StubSessionService, TestClient};
use serde_json::json;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::{TcpSocket, TcpStream};

const OFFLINE: &str = "online-mode = false";

async fn login(toml: &str, name: &str) -> LoginOutcome {
    let instance = common::start(toml).await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login(name, |_, _| {}).await.unwrap();
    instance.shutdown().await;
    outcome
}

fn reason(outcome: LoginOutcome) -> serde_json::Value {
    match outcome {
        LoginOutcome::Disconnected(r) => r,
        LoginOutcome::Finished(p) => panic!("expected a disconnect, got login for {p:?}"),
    }
}

#[tokio::test]
async fn offline_login_finishes_with_the_offline_id() {
    for toml in [OFFLINE, "online-mode = false\ncompression-threshold = -1"] {
        let LoginOutcome::Finished(profile) = login(toml, "Steve").await else {
            panic!("login did not finish");
        };
        assert_eq!(profile.name.as_str(), "Steve");
        assert_eq!(
            profile.id,
            orewyn::tools::testclient::auth::offline_uuid("Steve")
        );
        assert!(profile.properties.is_empty());
    }
}

#[tokio::test]
async fn a_different_protocol_version_is_refused() {
    let instance = common::start(OFFLINE).await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.handshake_as(770, Intent::Login).await.unwrap();
    let outcome = client
        .login_after_handshake("Steve", |_, _| {})
        .await
        .unwrap();
    assert_eq!(
        reason(outcome),
        json!({ "translate": "multiplayer.disconnect.incompatible", "with": [VERSION_NAME] })
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn transfers_are_refused_unless_allowed() {
    let instance = common::start(OFFLINE).await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.handshake(Intent::Transfer).await.unwrap();
    let outcome = client
        .login_after_handshake("Steve", |_, _| {})
        .await
        .unwrap();
    assert_eq!(
        reason(outcome),
        json!({ "translate": "multiplayer.disconnect.transfers_disabled" })
    );
    instance.shutdown().await;

    let instance = common::start("online-mode = false\nallow-transfers = true").await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.handshake(Intent::Transfer).await.unwrap();
    let outcome = client
        .login_after_handshake("Steve", |_, _| {})
        .await
        .unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bad_name_is_refused() {
    let outcome = login(OFFLINE, "has space").await;
    assert_eq!(
        reason(outcome),
        json!({ "text": "Invalid characters in username" })
    );
}

#[tokio::test]
async fn a_connection_over_the_limit_is_told_why() {
    let instance = common::start("online-mode = false\nmax-connections-per-address = 1").await;
    let _first = TestClient::connect(instance.local_addr()).await.unwrap();
    // Let the instance count the first connection.
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut second = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = second.login("Steve", |_, _| {}).await.unwrap();
    assert_eq!(
        reason(outcome),
        json!({ "text": "Too many connections from your address." })
    );
    instance.shutdown().await;
}

/// A socket that connects and sends nothing, from `source`.
async fn silent(instance: &Instance, source: &str) -> TcpStream {
    let socket = TcpSocket::new_v4().unwrap();
    socket.bind(format!("{source}:0").parse().unwrap()).unwrap();
    socket.connect(instance.local_addr()).await.unwrap()
}

/// Whether the instance closes `socket`, long before the login deadline.
async fn closes(socket: &mut TcpStream) -> bool {
    let mut byte = [0];
    let read = tokio::time::timeout(Duration::from_secs(5), socket.read(&mut byte));
    read.await.is_ok()
}

#[tokio::test]
async fn a_silent_socket_over_the_total_closes_at_once() {
    let instance = common::start("online-mode = false\nmax-connections = 2").await;
    let _first = silent(&instance, "127.0.0.1").await;
    let _second = silent(&instance, "127.0.0.1").await;
    assert!(closes(&mut silent(&instance, "127.0.0.1").await).await);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_address_over_its_share_takes_no_place_from_others() {
    let instance =
        common::start("online-mode = false\nmax-connections = 2\nmax-connections-per-address = 1")
            .await;
    let _held = silent(&instance, "127.0.0.2").await;
    let _over = silent(&instance, "127.0.0.2").await;
    let _more = silent(&instance, "127.0.0.2").await;
    let mut other = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = other.login("Steve", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    instance.shutdown().await;
}

fn online(stub: &StubSessionService) -> String {
    format!("services-discovery-url = {:?}", stub.discovery_url())
}

#[tokio::test]
async fn online_login_checks_the_session_and_encrypts() {
    let stub = StubSessionService::start().await.unwrap();
    let instance = common::start(&online(&stub)).await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let id = Uuid::from_u128(0x1234_5678_9abc_4def_8123_4567_89ab_cdef);
    let outcome = client
        .login("Alex", |name, server_id| stub.join(name, server_id, id))
        .await
        .unwrap();
    let LoginOutcome::Finished(profile) = outcome else {
        panic!("login did not finish: {outcome:?}");
    };
    assert_eq!(profile.id, id);
    assert_eq!(profile.name.as_str(), "Alex");
    assert_eq!(profile.properties[0].name.as_str(), "textures");
    assert_eq!(
        profile.properties[0].signature.as_ref().unwrap().as_str(),
        "c2ln"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn online_login_refuses_a_player_who_did_not_join() {
    let stub = StubSessionService::start().await.unwrap();
    let outcome = login(&online(&stub), "Alex").await;
    assert_eq!(
        reason(outcome),
        json!({ "translate": "multiplayer.disconnect.unverified_username" })
    );
}

#[tokio::test]
async fn online_login_says_when_the_session_service_is_down() {
    let stub = StubSessionService::start().await.unwrap();
    stub.set_down(true);
    let outcome = login(&online(&stub), "Alex").await;
    assert_eq!(
        reason(outcome),
        json!({ "translate": "multiplayer.disconnect.authservers_down" })
    );
}

#[tokio::test]
async fn a_player_who_joins_is_cached_outside_the_checkout() {
    let stub = StubSessionService::start().await.unwrap();
    let instance = common::start(&online(&stub)).await;
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client
        .login("Alex", |name, server_id| {
            stub.join(name, server_id, Uuid::from_u128(1));
        })
        .await
        .unwrap();
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    instance.shutdown().await;
    let cache = std::fs::read_to_string(common::user_cache()).unwrap_or_default();
    assert!(cache.contains("Alex"), "the cache of the test: {cache:?}");
}
