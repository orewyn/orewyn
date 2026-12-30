//! Play: joining the void world and staying connected.

use crate::common;
use crate::common::clock;

use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::play::serverbound::KeepAlive;
use orewyn::tools::testclient::protocol::generated::types::GameType;
use orewyn::tools::testclient::{KeptAlive, LoginOutcome, TestClient};

const FAST_KEEP_ALIVE: &str =
    "online-mode = false\nkeep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 400";

async fn in_play(instance: &orewyn::instance::Instance) -> TestClient {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = client.login("Steve", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    let seen = client.configure(None).await.unwrap();
    assert_eq!(seen.disconnected, None);
    client
}

#[tokio::test]
async fn a_player_joins_the_void_as_a_spectator() {
    let instance = common::start("online-mode = false").await;
    let mut client = in_play(&instance).await;
    let joined = client.join().await.unwrap();
    assert_eq!(joined.game_type, GameType::Spectator);
    assert_eq!(joined.dimension, "orewyn:world");
    assert!(joined.chunks_load_start);
    assert_eq!(joined.position, (0.5, 64.0, 0.5));
    instance.shutdown().await;
}

#[tokio::test]
async fn the_player_is_a_spectator_in_its_own_tab_list_before_chunks_load() {
    // Regression: the client reads its game mode from its tab-list entry.
    // Without one it is no spectator, waits for the chunk under it, and
    // shows "loading terrain" for 30 seconds.
    let instance = common::start("online-mode = false").await;
    let mut client = in_play(&instance).await;
    let joined = client.join().await.unwrap();
    assert_eq!(joined.own_mode_at_load_start, Some(GameType::Spectator));
}

#[tokio::test]
async fn an_answering_client_stays_connected() {
    let instance = common::start(FAST_KEEP_ALIVE).await;
    let mut client = in_play(&instance).await;
    client.join().await.unwrap();
    let kept = client
        .keep_alive_for(Duration::from_secs(1), true)
        .await
        .unwrap();
    let KeptAlive::Open(seen) = kept else {
        panic!("disconnected: {kept:?}")
    };
    assert!(seen >= 3, "only {seen} keep-alives");
    instance.shutdown().await;
}

/// Regression: a vanilla client that gets a keep-alive while it switches to play fails to
/// encode the answer and disconnects.
#[tokio::test]
async fn no_keep_alive_arrives_right_after_the_join() {
    let instance = common::start(
        "online-mode = false\nkeep-alive-interval-ms = 5000\nkeep-alive-timeout-ms = 20000",
    )
    .await;
    let mut client = in_play(&instance).await;
    client.join().await.unwrap();
    let kept = client
        .keep_alive_for(Duration::from_secs(1), true)
        .await
        .unwrap();
    assert_eq!(kept, KeptAlive::Open(0));
    let kept = client
        .keep_alive_for(Duration::from_secs(10), true)
        .await
        .unwrap();
    assert!(matches!(kept, KeptAlive::Open(1..)), "{kept:?}");
    instance.shutdown().await;
}

/// Regression: a ping in play got no answer, so a client's ping chart stayed empty.
#[tokio::test]
async fn a_ping_in_play_is_answered_with_its_time() {
    let instance = common::start("online-mode = false").await;
    let mut client = in_play(&instance).await;
    client.join().await.unwrap();
    assert_eq!(client.ping_in_play(-7).await.unwrap(), Some(-7));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_silent_client_times_out() {
    let instance = common::start(FAST_KEEP_ALIVE).await;
    let mut client = in_play(&instance).await;
    client.join().await.unwrap();
    let kept = client
        .keep_alive_for(Duration::from_secs(5), false)
        .await
        .unwrap();
    assert_eq!(kept, KeptAlive::Disconnected("disconnect.timeout".into()));
    instance.shutdown().await;
}

#[tokio::test]
async fn shutdown_tells_the_player_why() {
    let instance = common::start("online-mode = false").await;
    let mut client = in_play(&instance).await;
    client.join().await.unwrap();
    let stopping = tokio::spawn(instance.shutdown());
    let kept = client
        .keep_alive_for(Duration::from_secs(5), true)
        .await
        .unwrap();
    assert_eq!(
        kept,
        KeptAlive::Disconnected("multiplayer.disconnect.server_shutdown".into())
    );
    stopping.await.unwrap();
}

/// A client that still writes when the instance closes must get the reason, not a reset.
#[tokio::test]
async fn a_client_that_is_still_writing_reads_why_it_was_disconnected() {
    let instance = common::start("online-mode = false").await;
    let mut client = in_play(&instance).await;
    client.join().await.unwrap();
    let stopping = tokio::spawn(instance.shutdown());
    for _ in 0..5 {
        clock::sleep(Duration::from_millis(20)).await;
        client.send_packet(&KeepAlive { id: 0 }).await.unwrap();
    }
    let kept = client
        .keep_alive_for(Duration::from_secs(5), false)
        .await
        .unwrap();
    assert_eq!(
        kept,
        KeptAlive::Disconnected("multiplayer.disconnect.server_shutdown".into())
    );
    stopping.await.unwrap();
}

#[tokio::test]
async fn the_server_list_counts_players_in_play() {
    let instance = common::start("online-mode = false").await;
    let mut client = in_play(&instance).await;
    client.join().await.unwrap();
    let mut pinger = TestClient::connect(instance.local_addr()).await.unwrap();
    let status = pinger.status().await.unwrap();
    assert_eq!(status["players"]["online"], 1);
    instance.shutdown().await;
}
