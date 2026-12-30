//! The operators and bans that the game instances of a cluster share through
//! the service instance
//! ([ADR-0468](../../../../docs/adr/ADR-0468-the-cluster-shares-bans-and-operators.md)).

use crate::common::clock;
use crate::common::clock::hurry;
use orewyn::clock::SystemClock;
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::{Instance, Proxy};
use orewyn::net::link::{InstanceName, Role, certs};
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{LoginOutcome, Seen, TestClient};

use super::messages::{WAIT, proxy_before, start_game};
use super::play::join;
use super::players::served;
use super::service::{cluster, service_at};
use crate::common::lists::{Lists, may, offline, run};
use crate::common::ports::reserved;
use crate::common::worlds::seen;

/// Issues the certificates of game and proxy instance `n`, and returns their names.
pub(super) fn certified_pair(dir: &Path, n: u8) -> (String, String) {
    let (name, front) = (format!("game-{n}"), format!("proxy-{n}"));
    for (instance, role) in [(&name, Role::Game), (&front, Role::Proxy)] {
        // `cluster` has issued `game-1`.
        if !dir.join(format!("{instance}.key")).exists() {
            let instance: InstanceName = instance.parse().unwrap();
            certs::issue(dir, &instance, role, 1, &SystemClock).unwrap();
        }
    }
    (name, front)
}

/// Game instance `name`, linked to the service at `service`, with a proxy of
/// its own, so that a test client chooses the instance by the proxy.
async fn server(dir: &Path, n: u8, lists: &Lists, service: &str) -> (Instance, Proxy) {
    let (name, front) = certified_pair(dir, n);
    let extra = offline(lists, "");
    let game = start_game(dir, &name, &extra, &served(dir, &name, service), "").await;
    let proxy = proxy_before(dir, &front, &name, game.local_addr()).await;
    (game, proxy)
}

/// Logs in until the refusal holds `wanted`, or with `None` until the player
/// is let in: the lists of another instance arrive a moment later.
async fn login(address: SocketAddr, name: &str, wanted: Option<&str>) {
    let started = clock::now();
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
        assert!(clock::since(started) < WAIT, "{name}: {said:?}");
        clock::sleep(Duration::from_millis(200)).await;
    }
}

/// Waits until the client may run `ban`, or may not.
async fn operator(client: &mut TestClient, wanted: bool) {
    let started = clock::now();
    while may(client, "ban ") != wanted {
        assert!(clock::since(started) < WAIT, "operator stays {}", !wanted);
        seen(client, 200).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn bans_and_operators_hold_on_every_instance() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let address = reserved().to_string();
    let service = service_at(dir.path(), &address).await;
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
    let started = clock::now();
    let kicked = loop {
        assert!(clock::since(started) < WAIT, "Bob stays");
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
    let service = service_at(dir.path(), &address).await;
    login(there, "Eve", Some("offline")).await;
    login(there, "Mal", None).await;

    proxy_1.shutdown().await;
    proxy_2.shutdown().await;
    game_1.shutdown().await;
    game_2.shutdown().await;
    service.shutdown().await;
}
