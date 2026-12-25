//! Players of a proxy, on the kernel of a game instance, over the link.

#![allow(clippy::unwrap_used, reason = "tests")]

use std::fmt::Write as _;
use std::net::IpAddr;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, Proxy, WorldProviders};
use orewyn::model::{
    ClientAction, ClientInfo, ConnectionInfo, EdgeLink, LoginDecision, LoginRequest, PlayerCommand,
    PlayerProfile, StatusRequest, StatusView, Text,
};
use orewyn::net::link::{InstanceName, Role, certs};
use tokio::sync::mpsc::Receiver;
use uuid::Uuid;

use crate::common;

pub(crate) const WAIT: Duration = Duration::from_secs(30);

/// A game instance and a proxy that has linked it.
pub(crate) async fn cluster(
    dir: &std::path::Path,
    game_extra: &str,
) -> (Instance, Proxy, EdgeLink) {
    let (mut games, proxy) = cluster_of(dir, &[game_extra]).await;
    let edge = proxy.game("game-1").unwrap();
    (games.remove(0), proxy, edge)
}

/// Game instances `game-1`, `game-2` and so on, each with its extra config,
/// and a proxy that has linked them all.
pub(crate) async fn cluster_of(
    dir: &std::path::Path,
    games_extra: &[&str],
) -> (Vec<Instance>, Proxy) {
    cluster_with(dir, games_extra, "").await
}

/// Like [`cluster_of`], with extra top-level config for the proxy.
pub(crate) async fn cluster_with(
    dir: &std::path::Path,
    games_extra: &[&str],
    proxy_extra: &str,
) -> (Vec<Instance>, Proxy) {
    let (games, addresses) = games_of(dir, games_extra).await;
    let proxy = start_proxy(dir, "proxy-1", &addresses, proxy_extra).await;
    let mut linked = proxy.linked();
    tokio::time::timeout(WAIT, linked.wait_for(|linked| linked.len() == games.len()))
        .await
        .unwrap()
        .unwrap();
    (games, proxy)
}

/// The game instances of a new cluster, which has a certificate for a proxy
/// `proxy-1` too, and the lines of its `cluster.games`.
pub(crate) async fn games_of(
    dir: &std::path::Path,
    games_extra: &[&str],
) -> (Vec<Instance>, String) {
    certs::create_ca(dir).unwrap();
    let issue = |instance: &str, role| {
        let name: InstanceName = instance.parse().unwrap();
        certs::issue(dir, &name, role, 1).unwrap();
    };
    issue("proxy-1", Role::Proxy);
    let (mut games, mut addresses) = (Vec::new(), String::new());
    for (n, extra) in games_extra.iter().enumerate() {
        let name = format!("game-{}", n + 1);
        issue(&name, Role::Game);
        let game = start_game(dir, &name, extra, "", "").await;
        writeln!(addresses, "{name} = \"{}\"", game.local_addr()).unwrap();
        games.push(game);
    }
    (games, addresses)
}

/// A game instance called `name`, whose certificate is in `dir`, with more
/// lines for its top level, for `[cluster]` and for the table of its world.
pub(crate) async fn start_game(
    dir: &std::path::Path,
    name: &str,
    extra: &str,
    cluster: &str,
    world: &str,
) -> Instance {
    start_game_on("127.0.0.1:0", dir, name, extra, cluster, world).await
}

/// As [`start_game`], with the link on `listen`, such as that of an instance
/// that starts again.
pub(super) async fn start_game_on(
    listen: &str,
    dir: &std::path::Path,
    name: &str,
    extra: &str,
    cluster: &str,
    world: &str,
) -> Instance {
    let certificates = dir.display();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let cache = common::user_cache();
    let config = Config::from_toml(&format!(
        "data-dir = {data:?}\nuser-cache-file = {cache:?}\n{extra}mode = \"game\"\n[cluster]\nname = \"{name}\"\n\
         certificates = '{certificates}'\nlisten = \"{listen}\"\n{cluster}[worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n{world}"
    ))
    .unwrap();
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap()
}

/// A proxy whose certificate is in `dir`, with `games` as the lines of
/// `cluster.games`.
pub(crate) async fn start_proxy(
    dir: &std::path::Path,
    name: &str,
    games: &str,
    extra: &str,
) -> Proxy {
    proxy_in_cluster(dir, name, games, extra, "").await
}

/// Like [`start_proxy`], with more lines of its `[cluster]` table.
pub(super) async fn proxy_in_cluster(
    dir: &std::path::Path,
    name: &str,
    games: &str,
    extra: &str,
    cluster: &str,
) -> Proxy {
    let certificates = dir.display();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let config = Config::from_toml(&format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{extra}mode = \"proxy\"\n\
         [cluster]\nname = \"{name}\"\ncertificates = '{certificates}'\n{cluster}[cluster.games]\n{games}"
    ));
    Proxy::start(&config.unwrap()).await.unwrap()
}

pub(crate) fn profile(name: &str) -> PlayerProfile {
    PlayerProfile {
        uuid: Uuid::from_u128(u128::from(name.len() as u64)),
        name: name.to_owned(),
    }
}

pub(crate) fn connection() -> ConnectionInfo {
    ConnectionInfo {
        protocol: 0,
        host: "localhost".to_owned(),
        port: 25565,
        remote_ip: IpAddr::from([127, 0, 0, 1]),
        client: ClientInfo::default(),
        operator: 0,
    }
}

/// Logs in and joins, as the edge does.
async fn join(edge: &EdgeLink, name: &str) -> (PlayerProfile, Receiver<PlayerCommand>) {
    let profile = profile(name);
    let request = LoginRequest {
        profile: profile.clone(),
        connection: connection(),
        cookies: Vec::new(),
    };
    // A game instance that just started takes no identity for a few seconds.
    tokio::time::timeout(WAIT, async {
        while edge.login(request.clone()).await != LoginDecision::Allow {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    })
    .await
    .expect("the login is allowed");
    let commands = edge.joined(profile.clone(), connection());
    (profile, commands)
}

/// The first command that `wanted` accepts.
async fn until(
    commands: &mut Receiver<PlayerCommand>,
    wanted: impl Fn(&PlayerCommand) -> bool,
) -> PlayerCommand {
    tokio::time::timeout(WAIT, async {
        loop {
            let command = commands.recv().await.expect("the player is still there");
            if wanted(&command) {
                return command;
            }
        }
    })
    .await
    .expect("the command arrives")
}

fn says(command: &PlayerCommand, words: &str) -> bool {
    matches!(command, PlayerCommand::Message(text) if text.to_plain().contains(words))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_of_a_proxy_plays_on_a_game_instance() {
    let dir = tempfile::tempdir().unwrap();
    let (game, proxy, edge) = cluster(dir.path(), "").await;
    let status = edge
        .status(StatusRequest {
            connection: connection(),
            online: 0,
            defaults: StatusView {
                motd: Text::plain("hello"),
                version_name: "test".to_owned(),
                protocol: 0,
                online: 0,
                max: 20,
                sample: Vec::new(),
                favicon: None,
            },
        })
        .await;
    assert!(status.motd.is_none(), "{status:?}");

    let (first, mut one) = join(&edge, "first").await;
    // The chunks of the view cross the link and are whole again.
    let chunks = until(&mut one, |c| matches!(c, PlayerCommand::Chunks(_))).await;
    assert!(matches!(chunks, PlayerCommand::Chunks(chunks) if !chunks.is_empty()));

    let (second, mut two) = join(&edge, "second").await;
    edge.acted(orewyn::model::Acted::new(second.uuid, ClientAction::Chat("hi".into())).unwrap());
    until(&mut one, |c| says(c, "hi")).await;
    edge.left(second.uuid);
    // The game instance lets go of the player, so their queue ends.
    tokio::time::timeout(WAIT, async { while two.recv().await.is_some() {} })
        .await
        .unwrap();

    // A game instance that stops ends the connections of its players.
    game.shutdown().await;
    tokio::time::timeout(WAIT, async { while one.recv().await.is_some() {} })
        .await
        .unwrap();
    edge.left(first.uuid);
    proxy.shutdown().await;
}
