//! A player keeps their inventory and position across game instances that
//! share a service instance
//! ([ADR-0458](../../../../docs/adr/ADR-0458-a-game-instance-holds-its-players.md)).

use crate::common::clock;
use crate::common::clock::hurry;
use crate::common::scene;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::{Instance, Proxy, Service};
use orewyn::net::link::Role;
use orewyn::tools::testclient::{LoginOutcome, Seen, TestClient};

use super::messages::{WAIT, linked_games, start_game, start_proxy};
use super::play::join;
use super::service::{certify, service_at};
use super::switch::{ask, switch};
use crate::common::lists::{Lists, may, offline, run};
use crate::common::logs;
use crate::common::ports::reserved;

pub(super) struct Cluster {
    service: Option<Service>,
    service_address: String,
    games: Vec<Instance>,
    pub(super) proxy: Proxy,
}

pub(super) fn certificates(dir: &Path) {
    let instances = [
        ("service-1", Role::Service),
        ("proxy-1", Role::Proxy),
        ("game-1", Role::Game),
        ("game-2", Role::Game),
    ];
    certify(dir, &instances);
}

/// The lines of `[cluster]` that name the service instance.
pub(super) fn served(dir: &Path, name: &str, address: &str) -> String {
    let outbox = dir.join(format!("{name}.db"));
    format!(
        "outbox = '{}'\nservice.service-1 = \"{address}\"\n",
        outbox.display()
    )
}

pub(super) async fn service_linked(game: &Instance) {
    linked_to_service(game, true).await;
}

/// Waits until `game` is linked to its service instance, or until it is not.
pub(super) async fn linked_to_service(game: &Instance, wanted: bool) {
    let mut up = game.service_linked();
    let up = tokio::time::timeout(WAIT, up.wait_for(|up| *up == wanted)).await;
    up.unwrap().unwrap();
}

/// Starts the game instance `name`, linked to the service instance at `address`.
pub(super) async fn start_linked(
    dir: &Path,
    name: &str,
    extra: &str,
    address: &str,
    world: &str,
) -> Instance {
    let game = start_game(dir, name, extra, &served(dir, name, address), world).await;
    service_linked(&game).await;
    game
}

pub(super) async fn proxy_of(dir: &Path, games: &[(&str, &Instance)]) -> Proxy {
    proxy_with(dir, games, "").await
}

/// [`proxy_of`] with these lines in the proxy's config.
pub(super) async fn proxy_with(dir: &Path, games: &[(&str, &Instance)], extra: &str) -> Proxy {
    let mut addresses = String::new();
    for (name, game) in games {
        writeln!(addresses, "{name} = \"{}\"", game.local_addr()).unwrap();
    }
    let proxy = start_proxy(dir, "proxy-1", &addresses, extra).await;
    linked_games(&proxy, games.len()).await;
    proxy
}

/// A service, `game-1`, `game-2` and a proxy, on which `Ann` is an operator.
pub(super) async fn cluster(dir: &Path, ops: &Lists) -> Cluster {
    cluster_of_worlds(dir, ops, ["", ""]).await
}

/// [`cluster`], with more lines of the world table of each game instance.
pub(super) async fn cluster_of_worlds(dir: &Path, ops: &Lists, worlds: [&str; 2]) -> Cluster {
    cluster_with(dir, ops, &scene::line(), worlds).await
}

/// [`cluster_of_worlds`] with these plugins on each game instance.
pub(super) async fn cluster_with(
    dir: &Path,
    ops: &Lists,
    plugins: &str,
    worlds: [&str; 2],
) -> Cluster {
    // A switch that fails closes the connection, and only the log says why.
    logs::capture();
    certificates(dir);
    let address = reserved().to_string();
    let service = service_at(dir, &address).await;
    let extra = offline(ops, plugins);
    let mut games = Vec::new();
    for (name, world) in ["game-1", "game-2"].into_iter().zip(worlds) {
        games.push(start_linked(dir, name, &extra, &address, world).await);
    }
    // The proxy screens chat for spam and goes by its own list of operators.
    let linked = [("game-1", &games[0]), ("game-2", &games[1])];
    let proxy = proxy_with(dir, &linked, &ops.toml()).await;
    Cluster {
        service: Some(service),
        service_address: address,
        games,
        proxy,
    }
}

impl Cluster {
    pub(super) async fn stop(self) {
        self.proxy.shutdown().await;
        for game in self.games {
            game.shutdown().await;
        }
        if let Some(service) = self.service {
            service.shutdown().await;
        }
    }
}

/// `Ann` carries exactly `count` diamonds.
pub(super) async fn carries(ann: &mut TestClient, count: u32) {
    let got = format!("{:?}", run(ann, "clear Ann diamond 0").await);
    assert!(
        got.contains(&format!("Found {count} matching item")),
        "{got}"
    );
}

async fn stands_at(ann: &mut TestClient, x: f64) {
    let command = format!("execute if entity @a[name=Ann,x={x},y=63,z=8.5,distance=..1.5]");
    let got = format!("{:?}", run(ann, &command).await);
    assert!(got.contains("Test passed"), "{got}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_keeps_their_inventory_and_position_on_a_switch() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("players-switch");
    let cluster = cluster(dir.path(), &ops).await;
    let mut ann = join(cluster.proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    run(&mut ann, "scene give Ann 5 diamond").await;
    run(&mut ann, "scene teleport orewyn:world Ann 8.5 63 8.5").await;
    // The proxy holds the idle timeout, so a game instance has no command for it.
    assert!(may(&ann, "save-off"), "{:?}", ann.command_tree());
    assert!(!may(&ann, "setidletimeout"));

    switch(&mut ann, "instance game-2").await;
    carries(&mut ann, 5).await;
    stands_at(&mut ann, 8.5).await;
    // What happens there comes back, and nothing is there twice.
    run(&mut ann, "scene give Ann 2 diamond").await;
    for round in 0..3 {
        switch(&mut ann, "instance game-1").await;
        carries(&mut ann, 7 + round).await;
        switch(&mut ann, "instance game-2").await;
        carries(&mut ann, 7 + round).await;
        run(&mut ann, "scene give Ann 1 diamond").await;
    }
    cluster.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopped_instance_gives_its_players_to_the_others_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("players-stop");
    let mut cluster = cluster(dir.path(), &ops).await;
    let mut ann = join(cluster.proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    run(&mut ann, "scene give Ann 4 diamond").await;
    cluster.games.remove(0).shutdown().await;
    drop(ann);
    let started = clock::now();
    let mut ann = join(cluster.proxy.local_addr(), "Ann").await;
    carries(&mut ann, 4).await;
    // Released, not taken over, which takes 25 seconds.
    assert!(clock::since(started) < Duration::from_secs(20));
    cluster.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn without_the_service_a_join_is_refused_with_the_reason() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("players-outage");
    let mut cluster = cluster(dir.path(), &ops).await;
    let mut ann = join(cluster.proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    run(&mut ann, "scene give Ann 6 diamond").await;
    cluster.service.take().unwrap().shutdown().await;
    for game in &cluster.games {
        linked_to_service(game, false).await;
    }

    // A switch is refused, and the player goes on where they are.
    ask(&mut ann, "instance game-2", |seen| {
        assert_ne!(*seen, Seen::Reconfigure, "moved without their data");
        matches!(seen, Seen::Message(text) if text.contains("player data is unavailable"))
    })
    .await;
    carries(&mut ann, 6).await;
    let mut bob = TestClient::connect(cluster.proxy.local_addr())
        .await
        .unwrap();
    let outcome = bob.login("Bob", |_, _| {}).await.unwrap();
    let LoginOutcome::Disconnected(why) = outcome else {
        panic!("Bob joined without their data");
    };
    assert!(why.to_string().contains("player data is unavailable"));

    // The save of a player who left in the outage arrives afterwards.
    drop(ann);
    let service = service_at(dir.path(), &cluster.service_address).await;
    for game in &cluster.games {
        service_linked(game).await;
    }
    cluster.service = Some(service);
    let mut ann = join(cluster.proxy.local_addr(), "Ann").await;
    carries(&mut ann, 6).await;
    cluster.stop().await;
}
