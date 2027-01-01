//! One login of a player across two proxies
//! ([ADR-0302](../../../../docs/adr/ADR-0302-the-newest-login-wins-across-proxies.md)).

use crate::common::clock;
use crate::common::scene;
use orewyn::clock::SystemClock;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::{Instance, Proxy, Service};
use orewyn::tools::testclient::{Configured, KeptAlive, LoginOutcome, TestClient};

use super::external::{at, external, proxy};
use super::messages::{WAIT, linked_games, proxy_before, start_proxy};
use super::play::join;
use super::players::{carries, certificates, start_linked};
use super::service::service_at;
use crate::common::lists::{Lists, offline, run};
use crate::common::worlds::seen;

/// Sooner than the 25 seconds after which the service takes over the keys of
/// a lost instance, and the 40 that a join waits.
const AT_ONCE: Duration = Duration::from_secs(20);

/// A service, `game-1` and `game-2`, and certificates for two proxies.
struct Cluster {
    service: Service,
    games: [Instance; 2],
    _ops: Lists,
}

impl Cluster {
    async fn start(dir: &Path, name: &str) -> Self {
        certificates(dir);
        let proxy = "proxy-2".parse().unwrap();
        orewyn::net::link::certs::issue(
            dir,
            &proxy,
            orewyn::net::link::Role::Proxy,
            1,
            &SystemClock,
        )
        .unwrap();
        let ops = Lists::new(name);
        let service = service_at(dir, "127.0.0.1:0").await;
        let address = service.local_addr().to_string();
        let extra = offline(&ops, &scene::line());
        let game = async |name| start_linked(dir, name, &extra, &address, "").await;
        let games = [game("game-1").await, game("game-2").await];
        Self {
            service,
            games,
            _ops: ops,
        }
    }

    /// A proxy called `name` that sends every player to `game`, 1 or 2.
    async fn proxy(&self, dir: &Path, name: &str, game: usize) -> Proxy {
        let address = self.games[game - 1].local_addr();
        proxy_before(dir, name, &format!("game-{game}"), address).await
    }

    async fn stop(self) {
        for game in self.games {
            game.shutdown().await;
        }
        self.service.shutdown().await;
    }
}

/// The connection is closed with the reason of a second login.
async fn ended_by_a_newer_login(mut client: TestClient) {
    let kept = client.keep_alive_for(AT_ONCE, true).await.unwrap();
    let KeptAlive::Disconnected(why) = kept else {
        panic!("the first connection was not told why it ended: {kept:?}");
    };
    assert_eq!(why, "multiplayer.disconnect.duplicate_login");
}

/// `Ann` with 5 diamonds on the first proxy, then again on the second.
async fn logs_in_twice(name: &str, first_game: usize, second_game: usize) {
    let dir = tempfile::tempdir().unwrap();
    let cluster = Cluster::start(dir.path(), name).await;
    let first = cluster.proxy(dir.path(), "proxy-1", first_game).await;
    let second = cluster.proxy(dir.path(), "proxy-2", second_game).await;
    let mut old = join(first.local_addr(), "Ann").await;
    assert!(old.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    run(&mut old, "scene give Ann 5 diamond").await;

    let started = clock::now();
    let mut new = join(second.local_addr(), "Ann").await;
    assert!(new.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    assert!(clock::since(started) < AT_ONCE, "the second login waited");
    ended_by_a_newer_login(old).await;
    carries(&mut new, 5).await;

    first.shutdown().await;
    second.shutdown().await;
    cluster.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_through_another_proxy_ends_the_first_on_another_instance() {
    logs_in_twice("logins-across", 2, 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_through_another_proxy_ends_the_first_on_the_same_instance() {
    logs_in_twice("logins-same", 1, 1).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_players_of_a_killed_proxy_reconnect_through_the_other_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let cluster = Cluster::start(dir.path(), "logins-kill").await;
    // Its own runtime, whose end is its kill.
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let path = dir.path().to_owned();
    let address = cluster.games[1].local_addr();
    let killed = runtime
        .spawn(async move {
            let games = format!("game-2 = \"{address}\"\n");
            let proxy = start_proxy(&path, "proxy-1", &games, "").await;
            linked_games(&proxy, 1).await;
            proxy
        })
        .await
        .unwrap();
    let other = cluster.proxy(dir.path(), "proxy-2", 1).await;
    let mut ann = join(killed.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    run(&mut ann, "scene give Ann 7 diamond").await;
    carries(&mut ann, 7).await;

    runtime.shutdown_background();
    drop((ann, killed));
    let started = clock::now();
    let mut ann = join(other.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    assert!(clock::since(started) < AT_ONCE, "the reconnect waited");
    carries(&mut ann, 7).await;

    other.shutdown().await;
    cluster.stop().await;
}

/// A second login ends a connection that the proxy carries with the reason, in
/// configuration and in play.
#[tokio::test(flavor = "multi_thread")]
async fn a_second_login_tells_a_player_on_an_external_instance_why() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("external-logins");
    let lobby = external(&offline(&ops, "")).await;
    let externals = [("lobby", at(lobby.local_addr()))];
    let (_package, _games, proxy) = proxy(dir.path(), &ops, &externals, "").await;
    let front = proxy.local_addr();
    let why = "multiplayer.disconnect.duplicate_login";

    // Logged in, and not yet through configuration.
    let mut first = TestClient::connect(front).await.unwrap();
    let outcome = first.login("Lou", |_, _| {}).await.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");

    let mut second = join(front, "Lou").await;
    seen(&mut second, 400).await;
    let mut configuring = Configured::default();
    first
        .read_configuration(None, &mut configuring)
        .await
        .unwrap();
    assert_eq!(configuring.disconnected.as_deref(), Some(why));

    // In play.
    let _third = join(front, "Lou").await;
    let kept = second.keep_alive_for(WAIT, true).await.unwrap();
    assert_eq!(kept, KeptAlive::Disconnected(why.to_owned()));
}
