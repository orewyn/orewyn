//! A login that does not reach play gives up its own place and no other.

use std::net::SocketAddr;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{KeptAlive, LoginOutcome, TestClient};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

use crate::common;
use crate::common::lists::{Lists, offline};
use crate::common::movement::PATIENCE;
use crate::hostile::logged_in;

pub(crate) async fn finish(client: &mut TestClient) {
    let seen = client.configure(None).await.unwrap();
    assert_eq!(seen.disconnected, None);
    client.join().await.unwrap();
}

/// A connection to `server` through a relay of this test. The task ends once the instance has
/// closed the connection, which a client that is dropped cannot see itself.
async fn relay(server: SocketAddr) -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap();
    let closed = tokio::spawn(async move {
        let (client, _) = listener.accept().await.unwrap();
        let (mut from_client, mut to_client) = client.into_split();
        let server = TcpStream::connect(server).await.unwrap();
        let (mut from_server, mut to_server) = server.into_split();
        let up = async {
            let _ = tokio::io::copy(&mut from_client, &mut to_server).await;
            let _ = tokio::io::AsyncWriteExt::shutdown(&mut to_server).await;
        };
        let down = async {
            let _ = tokio::io::copy(&mut from_server, &mut to_client).await;
            // The client is gone; what the instance still says goes nowhere.
            let _ = tokio::io::copy(&mut from_server, &mut tokio::io::sink()).await;
        };
        tokio::join!(up, down);
    });
    (at, closed)
}

/// A login, as [`logged_in`], that [`abandon`] can drop.
async fn droppable(instance: &Instance, name: &str) -> (TestClient, JoinHandle<()>) {
    let (at, closed) = relay(instance.local_addr()).await;
    let mut client = TestClient::connect(at).await.unwrap();
    let outcome = client.login(name, |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    (client, closed)
}

/// Drops the connection and waits until the instance has seen it and let go.
async fn abandon((client, closed): (TestClient, JoinHandle<()>)) {
    drop(client);
    tokio::time::timeout(PATIENCE, closed)
        .await
        .expect("the instance closes the connection")
        .unwrap();
}

pub(crate) async fn assert_stays(client: &mut TestClient) {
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
    abandon(droppable(&instance, "Twin").await).await;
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
    abandon(droppable(&instance, "Slow").await).await;
    let _other = logged_in(&instance, "Other").await;
    assert_full(&instance, "Third").await;
    finish(&mut slow).await;
    assert_stays(&mut slow).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_second_login_keeps_its_place_when_the_player_in_play_leaves() {
    let instance = common::start("online-mode = false\nmax-players = 2").await;
    let (mut first, closed) = droppable(&instance, "Twin").await;
    finish(&mut first).await;
    let _second = logged_in(&instance, "Twin").await;
    abandon((first, closed)).await;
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
