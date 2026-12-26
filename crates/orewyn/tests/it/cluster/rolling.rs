//! A cluster upgrades one instance at a time: the service instance, then each
//! game instance, then each proxy
//! ([ADR-0303](../../../../docs/adr/ADR-0303-a-rolling-upgrade-goes-service-games-proxies.md)).
//!
//! An instance of the release before is this build speaking only the oldest
//! link version that it still speaks, `OLDEST`, so that each link of a half
//! upgraded cluster agrees on it.

#![allow(clippy::unwrap_used, reason = "tests")]

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use orewyn::config::{Cluster, Config};
use orewyn::instance::{Instance, Proxy, Service, protocol};
use orewyn::net::link::{Role, certs};
use orewyn::tools::testclient::TestClient;

use super::balancer::{Proxies, balancer};
use super::configs::{game_config, proxy_config, start_instance};
use super::failover::moved;
use super::messages::WAIT;
use super::play::join;
use super::players::{certificates, served, service_linked};
use super::proxy_stop::{arrive, sent_to};
use super::service::service_config;
use crate::common::lists::{Lists, offline, run};

const GAMES: [&str; 2] = ["game-1", "game-2"];
const PROXIES: [&str; 2] = ["proxy-1", "proxy-2"];

/// Makes `config` that of an instance of the oldest release still spoken to, or
/// of this one.
fn release(config: &mut Config, old: bool) {
    let (Cluster::Proxy { member, .. }
    | Cluster::Game { member, .. }
    | Cluster::Service { member, .. }) = &mut config.cluster
    else {
        panic!("not part of a cluster");
    };
    member.link_version = old.then_some(protocol::OLDEST.0);
}

/// The example cluster of the guide: a service instance, two game instances
/// and two proxies behind a load balancer.
struct Running {
    dir: PathBuf,
    ops: Lists,
    service: Option<Service>,
    service_address: String,
    games: [Option<Instance>; 2],
    /// The link addresses, which a game instance keeps over a restart.
    links: [String; 2],
    proxies: [Option<Proxy>; 2],
    up: Proxies,
    balancer: SocketAddr,
}

impl Running {
    async fn start(dir: PathBuf, old: bool) -> Self {
        certificates(&dir);
        certs::issue(&dir, &"proxy-2".parse().unwrap(), Role::Proxy, 1).unwrap();
        let up = Proxies::default();
        let mut cluster = Self {
            balancer: balancer(Arc::clone(&up)).await,
            ops: Lists::new("rolling-upgrade"),
            service: None,
            service_address: "127.0.0.1:0".to_owned(),
            games: [None, None],
            links: ["127.0.0.1:0".to_owned(), "127.0.0.1:0".to_owned()],
            proxies: [None, None],
            up,
            dir,
        };
        cluster.start_service(old).await;
        for n in 0..2 {
            cluster.start_game(n, old).await;
        }
        for n in 0..2 {
            cluster.start_proxy(n, old).await;
        }
        cluster
    }

    async fn start_service(&mut self, old: bool) {
        let mut config = service_config(&self.dir, &self.service_address);
        release(&mut config, old);
        let service = Service::start(&config).await.unwrap();
        self.service_address = service.local_addr().to_string();
        self.service = Some(service);
    }

    async fn start_game(&mut self, n: usize, old: bool) {
        let name = GAMES[n];
        let extra = offline(&self.ops, "");
        let lines = served(&self.dir, name, &self.service_address);
        let mut config = game_config(&self.links[n], &self.dir, name, &extra, &lines, "");
        release(&mut config, old);
        let game = start_instance(&config).await;
        service_linked(&game).await;
        self.links[n] = game.local_addr().to_string();
        self.games[n] = Some(game);
    }

    async fn start_proxy(&mut self, n: usize, old: bool) {
        let games = format!(
            "game-1 = \"{}\"\ngame-2 = \"{}\"\n",
            self.links[0], self.links[1]
        );
        let to = format!("transfer-to = \"{}\"\n", self.balancer);
        let accepting = "allow-transfers = true\n";
        let mut config = proxy_config(&self.dir, PROXIES[n], &games, accepting, &to);
        release(&mut config, old);
        let proxy = Proxy::start(&config).await.unwrap();
        self.up.lock().unwrap()[n] = Some(proxy.local_addr());
        self.proxies[n] = Some(proxy);
        self.all_linked().await;
    }

    /// Every proxy that runs has linked both game instances.
    async fn all_linked(&self) {
        for proxy in self.proxies.iter().flatten() {
            let mut linked = proxy.linked();
            let both = tokio::time::timeout(WAIT, linked.wait_for(|l| l.len() == 2));
            both.await.unwrap().unwrap();
        }
    }

    /// Restarts the service instance while the players play on. What they get
    /// while it is away stays theirs: the drains that follow move it through
    /// the service instance.
    async fn upgrade_service(&mut self, ann: &mut TestClient, had: &mut u32) {
        let mut up: Vec<_> = self
            .games
            .iter()
            .flatten()
            .map(Instance::service_linked)
            .collect();
        self.service.take().unwrap().shutdown().await;
        for up in &mut up {
            let down = tokio::time::timeout(WAIT, up.wait_for(|up| !*up));
            down.await.unwrap().unwrap();
        }
        give(ann, had).await;
        self.start_service(false).await;
        for game in self.games.iter().flatten() {
            service_linked(game).await;
        }
    }

    /// Restarts game instance `n`, which moves its players to the other one.
    async fn upgrade_game(&mut self, n: usize, ann: &mut TestClient, bob: &mut TestClient) {
        let stop = tokio::spawn(self.games[n].take().unwrap().shutdown());
        tokio::join!(moved(ann), moved(bob));
        stop.await.unwrap();
        self.start_game(n, false).await;
        self.all_linked().await;
    }

    /// Restarts proxy `n`, whose players come back through the load balancer.
    async fn upgrade_proxy(&mut self, n: usize, players: &mut [(&str, &mut TestClient, usize)]) {
        self.up.lock().unwrap()[n] = None;
        let stop = tokio::spawn(self.proxies[n].take().unwrap().shutdown());
        for (name, client, on) in players {
            if *on != n {
                continue;
            }
            assert_eq!(sent_to(client).await, self.balancer);
            **client = arrive(self.balancer, name).await;
            assert!(client.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
            *on = 1 - n;
        }
        stop.await.unwrap();
        self.start_proxy(n, false).await;
    }

    async fn stop(self) {
        for proxy in self.proxies.into_iter().flatten() {
            proxy.shutdown().await;
        }
        for game in self.games.into_iter().flatten() {
            game.shutdown().await;
        }
        self.service.unwrap().shutdown().await;
    }
}

/// One more diamond for each of `Ann` and `Bob`, who then carry `had`.
async fn give(ann: &mut TestClient, had: &mut u32) {
    run(ann, "give Ann diamond 1").await;
    run(ann, "give Bob diamond 1").await;
    *had += 1;
}

/// Both players are there and carry exactly `had` diamonds.
async fn both_carry(ann: &mut TestClient, had: u32) {
    for name in ["Ann", "Bob"] {
        let got = format!("{:?}", run(ann, &format!("clear {name} diamond 0")).await);
        let found = format!("Found {had} matching item");
        assert!(got.contains(&found), "{name}: {got}");
    }
}

/// Reads what `Bob` was sent, which answers the keep-alives: only `Ann` is
/// read all the time, and a client that is silent for long is dropped.
async fn listen(bob: &mut TestClient) {
    bob.seen_for(Duration::from_millis(100)).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_rolling_upgrade_drops_no_player_and_loses_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut cluster = Running::start(dir.path().to_owned(), true).await;
    let first = |n: usize| cluster.proxies[n].as_ref().unwrap().local_addr();
    let mut ann = join(first(0), "Ann").await;
    let mut bob = join(first(1), "Bob").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    assert!(bob.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    let (mut had, mut ann_on, mut bob_on) = (0, 0, 1);

    // From the release before to this one, and then a restart of this one.
    for _ in 0..2 {
        listen(&mut bob).await;
        give(&mut ann, &mut had).await;
        cluster.upgrade_service(&mut ann, &mut had).await;
        both_carry(&mut ann, had).await;
        for n in 0..2 {
            listen(&mut bob).await;
            give(&mut ann, &mut had).await;
            cluster.upgrade_game(n, &mut ann, &mut bob).await;
            both_carry(&mut ann, had).await;
        }
        for n in 0..2 {
            listen(&mut bob).await;
            give(&mut ann, &mut had).await;
            let mut players = [("Ann", &mut ann, ann_on), ("Bob", &mut bob, bob_on)];
            cluster.upgrade_proxy(n, &mut players).await;
            (ann_on, bob_on) = (players[0].2, players[1].2);
            both_carry(&mut ann, had).await;
        }
    }
    cluster.stop().await;
}
