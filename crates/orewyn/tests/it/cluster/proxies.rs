//! Players of two proxies of one game instance see each other
//! ([ADR-0402](../../../../docs/adr/ADR-0402-players-of-other-proxies.md)).

#![allow(clippy::unwrap_used, reason = "tests")]

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use orewyn::net::link::{InstanceName, Role, certs};
use orewyn::tools::testclient::{LoginOutcome, Other, TestClient};
use uuid::Uuid;

use super::messages::{WAIT, cluster_of, start_proxy};

/// A client in play, and its own entity ID.
async fn join(address: SocketAddr, name: &str) -> (TestClient, i32) {
    // A game instance that just started takes no identity for a few seconds.
    let started = Instant::now();
    loop {
        let mut client = TestClient::connect(address).await.unwrap();
        if let LoginOutcome::Finished(_) = client.login(name, |_, _| {}).await.unwrap() {
            client.configure(None).await.unwrap();
            let joined = client.join().await.unwrap();
            return (client, joined.entity_id);
        }
        assert!(started.elapsed() < WAIT, "the login is refused");
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// The UUID and entity ID of `name`, from the tab list entry and the entity
/// that the client is shown.
fn shown(seen: &[Other], name: &str) -> (Uuid, i32) {
    let listed = seen.iter().find_map(|o| match o {
        Other::Listed {
            uuid,
            name: Some(listed),
            ..
        } if listed == name => Some(*uuid),
        _ => None,
    });
    let listed = listed.unwrap_or_else(|| panic!("{name} is not listed: {seen:?}"));
    let entity = seen.iter().find_map(|o| match o {
        Other::Spawned { id, uuid, .. } if *uuid == listed => Some(*id),
        _ => None,
    });
    let entity = entity.unwrap_or_else(|| panic!("{name} is not spawned: {seen:?}"));
    (listed, entity)
}

async fn watch(client: &mut TestClient) -> Vec<Other> {
    client.others_for(Duration::from_secs(3)).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn players_of_two_proxies_of_a_game_instance_see_each_other() {
    let dir = tempfile::tempdir().unwrap();
    let (mut games, first) = cluster_of(dir.path(), &[""]).await;
    let name: InstanceName = "proxy-2".parse().unwrap();
    certs::issue(dir.path(), &name, Role::Proxy, 1).unwrap();
    let address = format!("game-1 = \"{}\"\n", games[0].local_addr());
    let second = start_proxy(dir.path(), "proxy-2", &address, "").await;
    let mut linked = second.linked();
    tokio::time::timeout(WAIT, linked.wait_for(|linked| linked.len() == 1))
        .await
        .unwrap()
        .unwrap();

    let (mut alex, alex_own) = join(first.local_addr(), "alex").await;
    watch(&mut alex).await;
    let (mut steve, steve_own) = join(second.local_addr(), "steve").await;
    let (by_alex, by_steve) = (watch(&mut alex).await, watch(&mut steve).await);
    let (steve_uuid, steve_on_first) = shown(&by_alex, "steve");
    let (_, alex_on_second) = shown(&by_steve, "alex");
    // Each proxy numbers the entities of its own clients.
    assert_ne!(steve_on_first, alex_own);
    assert_ne!(alex_on_second, steve_own);

    drop(steve);
    let left = watch(&mut alex).await;
    let unlisted = Other::Unlisted(vec![steve_uuid]);
    let removed = Other::Removed(vec![steve_on_first]);
    assert!(left.contains(&unlisted), "{left:?}");
    assert!(left.contains(&removed), "{left:?}");

    // A later stay of the same player is shown again.
    let (_steve, _) = join(second.local_addr(), "steve").await;
    shown(&watch(&mut alex).await, "steve");

    first.shutdown().await;
    second.shutdown().await;
    games.remove(0).shutdown().await;
}
