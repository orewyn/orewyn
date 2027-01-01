//! Clients of a proxy see what clients of a standalone instance see
//! ([ADR-0293](../../../../docs/adr/ADR-0293-the-client-view-in-the-proxy.md)).

use crate::common::clock;
use orewyn::clock::SystemClock;
use std::net::SocketAddr;
use std::time::Duration;

use orewyn::net::link::{Role, certs};
use orewyn::protocol::generated::{login, play};
use orewyn::protocol::{Decode, Encode, Packet, State};
use orewyn::tools::testclient::{Captured, LoginOutcome, Seen, TestClient};

use super::external::external;
use super::messages::{WAIT, cluster, cluster_with, start_game, start_proxy};
use crate::common;
use crate::common::answers::heard;
use crate::common::folders::pack_meta;
use crate::pack_content::{id, put, tag};

/// A client in play, keeping every frame it got.
pub(crate) async fn join(address: SocketAddr, name: &str) -> TestClient {
    // A game instance that just started takes no identity for a few seconds.
    let started = clock::now();
    loop {
        let mut client = TestClient::connect(address).await.unwrap();
        client.record();
        match client.join_offline(name).await {
            Ok(()) => return client,
            Err(e) => assert!(clock::since(started) < WAIT, "{e}"),
        }
        clock::sleep(Duration::from_millis(500)).await;
    }
}

async fn pump(client: &mut TestClient) {
    let seen = client
        .pump_play(clock::now() + Duration::from_secs(3))
        .await
        .unwrap();
    assert!(!seen.closed, "{:?}", seen.reason);
}

/// Vanilla sends an entity's position every 3 s even if it has not moved, so how often this
/// comes depends on how long a session takes.
fn moves_nothing(payload: &[u8]) -> bool {
    let id = u8::try_from(play::clientbound::MoveEntityPos::ID).ok();
    payload.first() == id.as_ref() && payload.ends_with(&[0; 6])
}

/// An unsigned chat line is stamped with the time that it is relayed.
fn untimed(payload: Vec<u8>, state: State) -> Vec<u8> {
    let id = u8::try_from(play::clientbound::PlayerChat::ID).ok();
    if state != State::Play || payload.first() != id.as_ref() {
        return payload;
    }
    let mut rest = &payload[1..];
    let mut chat = play::clientbound::PlayerChat::decode(&mut rest).unwrap();
    chat.body.timestamp = 0;
    let mut out = vec![payload[0]];
    chat.encode(&mut out);
    out
}

/// The frames that say the same on every run: not those that carry a clock,
/// a random session or the pace of the chunk batches, or that only a clock sends.
fn comparable(frames: Vec<Captured>) -> Vec<(u8, Vec<u8>)> {
    let skipped = [
        (State::Login, login::clientbound::LoginFinished::ID),
        (State::Play, play::clientbound::KeepAlive::ID),
        (State::Play, play::clientbound::Ping::ID),
        (State::Play, play::clientbound::SetTime::ID),
        (State::Play, play::clientbound::ChunkBatchStart::ID),
        (State::Play, play::clientbound::ChunkBatchFinished::ID),
    ];
    let mut frames: Vec<(u8, Vec<u8>)> = frames
        .into_iter()
        .filter(|f| {
            let timed = f.state == State::Play && moves_nothing(&f.payload);
            let is_skipped = skipped.iter().any(|(state, id)| {
                *state == f.state && f.payload.first() == u8::try_from(*id).ok().as_ref()
            });
            !(timed || is_skipped)
        })
        .map(|f| {
            let state =
                u8::from(f.state == State::Play) + 2 * u8::from(f.state == State::Configuration);
            (state, untimed(f.payload, f.state))
        })
        .collect();
    // When a chunk batch goes out depends on the client's pace.
    frames.sort_unstable();
    frames
}

/// One session: a player joins, a second one joins, talks and moves.
async fn session(address: SocketAddr) -> Vec<(u8, Vec<u8>)> {
    let mut watcher = join(address, "watcher").await;
    pump(&mut watcher).await;
    let mut walker = join(address, "walker").await;
    pump(&mut walker).await;
    walker.say("hello").await.unwrap();
    walker.move_to(2.5, 64.0, 2.5).await.unwrap();
    pump(&mut walker).await;
    pump(&mut watcher).await;
    comparable(watcher.take_recording())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_of_a_proxy_sees_what_a_client_of_a_standalone_instance_sees() {
    let alone = external("online-mode = false\n").await;
    let expected = session(alone.local_addr()).await;
    alone.shutdown().await;

    let dir = tempfile::tempdir().unwrap();
    // Without the command that only a proxy has, its command tree is the instance's.
    let off = "commands.disabled = [\"proxy-version\"]\n";
    let (mut games, proxy) = cluster_with(dir.path(), &[""], off).await;
    let seen = session(proxy.local_addr()).await;
    proxy.shutdown().await;
    games.remove(0).shutdown().await;

    let only = |a: &[(u8, Vec<u8>)], b: &[(u8, Vec<u8>)]| {
        let mut left = b.to_vec();
        a.iter()
            .filter(|f| match left.iter().position(|g| g == *f) {
                Some(at) => {
                    left.swap_remove(at);
                    false
                }
                None => true,
            })
            .map(|(state, p)| (*state, p.iter().take(24).copied().collect::<Vec<u8>>()))
            .collect::<Vec<_>>()
    };
    assert!(expected.len() > 40, "{}", expected.len());
    assert_eq!(
        only(&expected, &seen),
        [],
        "only on the standalone instance"
    );
    assert_eq!(only(&seen, &expected), [], "only through the proxy");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_of_a_proxy_gets_the_tags_of_the_game_instance_s_data_packs() {
    let folder = tempfile::tempdir().unwrap();
    pack_meta(folder.path(), "p");
    let only = r#"{"replace": true, "values": ["minecraft:dirt"]}"#;
    put(folder.path(), "minecraft/tags/block/wool.json", only);
    let world = format!(
        "storage = \"vanilla:anvil\"\npath = {:?}\n",
        folder.path().display()
    );
    let dir = tempfile::tempdir().unwrap();
    certs::create_ca(dir.path(), &SystemClock).unwrap();
    for (name, role) in [("game-1", Role::Game), ("proxy-1", Role::Proxy)] {
        certs::issue(dir.path(), &name.parse().unwrap(), role, 1, &SystemClock).unwrap();
    }
    let game = start_game(dir.path(), "game-1", "", "", &world).await;
    let games = format!("game-1 = \"{}\"\n", game.local_addr());
    let proxy = start_proxy(dir.path(), "proxy-1", &games, "").await;

    // Until the game instance is linked and takes identities, a login is refused.
    let started = clock::now();
    let mut client = loop {
        let mut client = TestClient::connect(proxy.local_addr()).await.unwrap();
        let outcome = client.login("Ann", |_, _| {}).await;
        if matches!(outcome, Ok(LoginOutcome::Finished(_))) {
            break client;
        }
        assert!(clock::since(started) < WAIT, "{outcome:?}");
        clock::sleep(Duration::from_millis(500)).await;
    };
    let configured = client.configure(None).await.unwrap();

    let dirt = id("minecraft:block", "dirt");
    assert_eq!(
        tag(&configured, "minecraft:block", "minecraft:wool"),
        [dirt]
    );
    proxy.shutdown().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_whitelist_of_a_game_instance_holds_behind_a_proxy() {
    let dir = tempfile::tempdir().unwrap();
    let list = dir.path().join("whitelist.json");
    let extra = format!("white-list = true\nwhitelist-file = '{}'\n", list.display());
    let (game, proxy, _) = cluster(dir.path(), &extra).await;
    let started = clock::now();
    let refused = loop {
        let mut client = TestClient::connect(proxy.local_addr()).await.unwrap();
        let error = client
            .join_offline("stranger")
            .await
            .unwrap_err()
            .to_string();
        // Before that, the game instance takes no identity at all.
        if error.contains("white-listed") || clock::since(started) > WAIT {
            break error;
        }
        clock::sleep(Duration::from_millis(500)).await;
    };
    assert!(refused.contains("white-listed"), "{refused}");
    proxy.shutdown().await;
    game.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_of_a_game_instance_reads_the_figures_of_a_proxys_client() {
    let dir = tempfile::tempdir().unwrap();
    let package = common::plugins::package_of("orewyn_test_health");
    let plugins = format!(
        "online-mode = false\nplugins = {{ dir = {:?}, cache-dir = \"\", approve-all-permissions = true }}\n",
        package.path.display().to_string()
    );
    let (game, proxy, _edge) = cluster(dir.path(), &plugins).await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    pump(&mut ann).await;
    ann.send_packet(&play::serverbound::KeepAlive { id: -5 })
        .await
        .unwrap();
    let seen = heard(&mut ann, "unasked 1 ").await;
    let refused = |s: &Seen| matches!(s, Seen::Message(t) if t.contains("unasked 1 "));
    assert!(seen.iter().any(refused), "{seen:?}");
    proxy.shutdown().await;
    game.shutdown().await;
}
