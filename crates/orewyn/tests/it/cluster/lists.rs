//! The operators and bans that the game instances of a cluster share through
//! the service instance
//! ([ADR-0468](../../../../docs/adr/ADR-0468-the-cluster-shares-bans-and-operators.md)).

#![allow(clippy::unwrap_used, reason = "tests")]

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::path::Path;
use std::time::{Duration, Instant};

use orewyn::config::Config;
use orewyn::instance::{Instance, Proxy, Service, WorldProviders};
use orewyn::net::link::{InstanceName, Role, certs};
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{LoginOutcome, Seen, TestClient};

use super::messages::{WAIT, start_proxy};
use super::play::join;
use super::service::{cluster, service_config};
use crate::common;
use common::lists::{Lists, may, offline, run};
use common::worlds::seen;

/// Game instance `name`, linked to the service at `service`, with a proxy of
/// its own, so that a test client chooses the instance by the proxy.
async fn server(dir: &Path, n: u8, lists: &Lists, service: &str) -> (Instance, Proxy) {
    let (name, front) = (format!("game-{n}"), format!("proxy-{n}"));
    for (instance, role) in [(&name, Role::Game), (&front, Role::Proxy)] {
        // `cluster` has issued `game-1`.
        if !dir.join(format!("{instance}.key")).exists() {
            let instance: InstanceName = instance.parse().unwrap();
            certs::issue(dir, &instance, role, 1).unwrap();
        }
    }
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let (certificates, cache) = (dir.display(), common::user_cache());
    let outbox = dir.join(format!("{name}.db"));
    let extra = offline(lists, "");
    let config = Config::from_toml(&format!(
        "data-dir = {data:?}\nuser-cache-file = {cache:?}\n{extra}mode = \"game\"\n\
         [cluster]\nname = \"{name}\"\ncertificates = '{certificates}'\n\
         listen = \"127.0.0.1:0\"\noutbox = '{}'\n[cluster.service]\nservice-1 = \"{service}\"\n\
         [worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n\
         spawn = [0.5, 63.0, 0.5]\n",
        outbox.display()
    ))
    .unwrap();
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    let game = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    let mut games = String::new();
    writeln!(games, "{name} = \"{}\"", game.local_addr()).unwrap();
    let proxy = start_proxy(dir, &front, &games, "").await;
    let mut linked = proxy.linked();
    tokio::time::timeout(WAIT, linked.wait_for(|linked| linked.len() == 1))
        .await
        .unwrap()
        .unwrap();
    (game, proxy)
}

/// Logs in until the refusal holds `wanted`, or with `None` until the player
/// is let in: the lists of another instance arrive a moment later.
async fn login(address: SocketAddr, name: &str, wanted: Option<&str>) {
    let started = Instant::now();
    loop {
        let mut client = TestClient::connect(address).await.unwrap();
        // A game instance that just started takes no identity for a few
        // seconds, so a try may also fail.
        let said = client.login(name, |_, _| {}).await;
        let done = match (wanted, &said) {
            (Some(wanted), Ok(LoginOutcome::Disconnected(reason))) => {
                reason.to_string().contains(wanted)
            }
            (None, Ok(LoginOutcome::Finished(_))) => true,
            _ => false,
        };
        if done {
            return;
        }
        assert!(started.elapsed() < WAIT, "{name}: {said:?}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// Waits until the client may run `ban`, or may not.
async fn operator(client: &mut TestClient, wanted: bool) {
    let started = Instant::now();
    while may(client, "ban ") != wanted {
        assert!(started.elapsed() < WAIT, "operator stays {}", !wanted);
        seen(client, 200).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn bans_and_operators_hold_on_every_instance() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let service = Service::start(&service_config(dir.path(), "127.0.0.1:0"))
        .await
        .unwrap();
    let address = service.local_addr().to_string();
    // Only the first instance has files from before: `Ann` is an operator and
    // `Mal` is banned.
    let (first, second) = (Lists::new("shared-1"), Lists::new("shared-2"));
    std::fs::remove_file(second.path("ops.json")).unwrap();
    let mal = offline_uuid("Mal");
    first.write(
        "banned-players.json",
        &format!(r#"[{{"uuid":"{mal}","name":"Mal","reason":"before"}}]"#),
    );
    let (game_1, proxy_1) = server(dir.path(), 1, &first, &address).await;
    let (game_2, proxy_2) = server(dir.path(), 2, &second, &address).await;
    let there = proxy_2.local_addr();
    login(there, "Mal", Some("before")).await;

    let mut ann = join(proxy_1.local_addr(), "Ann").await;
    let mut bob = join(there, "Bob").await;
    operator(&mut bob, false).await;
    run(&mut ann, "op Bob").await;
    operator(&mut bob, true).await;
    run(&mut ann, "deop Bob").await;
    operator(&mut bob, false).await;

    run(&mut ann, "ban Bob spam").await;
    let started = Instant::now();
    let kicked = loop {
        assert!(started.elapsed() < WAIT, "Bob stays");
        if let Some(Seen::Disconnected(reason)) =
            bob.next_seen(Duration::from_secs(1)).await.unwrap()
        {
            break reason;
        }
    };
    assert!(kicked.contains("banned"), "{kicked}");
    login(there, "Bob", Some("spam")).await;
    run(&mut ann, "pardon Bob").await;
    login(there, "Bob", None).await;
    assert!(!second.read("banned-players.json").contains("Bob"));

    // What changes while the service is down arrives when it is back.
    service.shutdown().await;
    run(&mut ann, "ban Eve offline").await;
    run(&mut ann, "pardon Mal").await;
    let service = Service::start(&service_config(dir.path(), &address))
        .await
        .unwrap();
    login(there, "Eve", Some("offline")).await;
    login(there, "Mal", None).await;

    proxy_1.shutdown().await;
    proxy_2.shutdown().await;
    game_1.shutdown().await;
    game_2.shutdown().await;
    service.shutdown().await;
}
