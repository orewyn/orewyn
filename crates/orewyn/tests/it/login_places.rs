//! A login that does not reach play gives up its own place and no other.

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{KeptAlive, LoginOutcome, TestClient};

use crate::common;
use crate::common::lists::{Lists, offline};

async fn logged_in(instance: &Instance, name: &str) -> TestClient {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login(name, |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    client
}

async fn finish(client: &mut TestClient) {
    let seen = client.configure(None).await.unwrap();
    assert_eq!(seen.disconnected, None);
    client.join().await.unwrap();
}

/// Drops a connection in configuration and gives the instance time to see it.
async fn abandon(client: TestClient) {
    drop(client);
    tokio::time::sleep(Duration::from_millis(500)).await;
}

async fn assert_stays(client: &mut TestClient) {
    let kept = client
        .keep_alive_for(Duration::from_millis(500), true)
        .await
        .unwrap();
    assert!(matches!(kept, KeptAlive::Open(_)), "{kept:?}");
}

async fn assert_full(instance: &Instance, name: &str) {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login(name, |_, _| {}).await.unwrap();
    let LoginOutcome::Disconnected(reason) = outcome else {
        panic!("{name} got in over max-players: {outcome:?}");
    };
    assert!(reason.to_string().contains("full"), "{reason}");
}

#[tokio::test]
async fn a_dropped_second_login_leaves_the_player_in_play() {
    let instance = common::start("online-mode = false").await;
    let mut first = logged_in(&instance, "Twin").await;
    finish(&mut first).await;
    abandon(logged_in(&instance, "Twin").await).await;
    assert_stays(&mut first).await;
    let mut ping = TestClient::connect(instance.local_addr()).await.unwrap();
    let status = ping.status().await.unwrap();
    assert_eq!(status["players"]["online"], 1, "{status}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dropped_second_login_keeps_the_place_of_the_first_login() {
    let instance = common::start("online-mode = false\nmax-players = 2").await;
    let mut slow = logged_in(&instance, "Slow").await;
    abandon(logged_in(&instance, "Slow").await).await;
    let _other = logged_in(&instance, "Other").await;
    assert_full(&instance, "Third").await;
    finish(&mut slow).await;
    assert_stays(&mut slow).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_second_login_keeps_its_place_when_the_player_in_play_leaves() {
    let instance = common::start("online-mode = false\nmax-players = 2").await;
    let mut first = logged_in(&instance, "Twin").await;
    finish(&mut first).await;
    let _second = logged_in(&instance, "Twin").await;
    abandon(first).await;
    let _other = logged_in(&instance, "Other").await;
    assert_full(&instance, "Third").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn only_an_operator_with_the_flag_joins_a_full_instance() {
    let lists = Lists::new("bypass");
    let entry = |name: &str, level: u8, bypasses: bool| {
        let uuid = offline_uuid(name);
        format!(
            r#"{{"uuid":"{uuid}","name":"{name}","level":{level},"bypassesPlayerLimit":{bypasses}}}"#
        )
    };
    let ops = [entry("Ann", 4, false), entry("Vip", 0, true)];
    lists.write("ops.json", &format!("[{}]", ops.join(",")));
    let instance = common::start(&offline(&lists, "max-players = 1")).await;
    let mut first = logged_in(&instance, "Steve").await;
    finish(&mut first).await;
    assert_full(&instance, "Alex").await;
    assert_full(&instance, "Ann").await;
    let mut vip = logged_in(&instance, "Vip").await;
    finish(&mut vip).await;
    assert_stays(&mut vip).await;
    assert_stays(&mut first).await;
    instance.shutdown().await;
}
