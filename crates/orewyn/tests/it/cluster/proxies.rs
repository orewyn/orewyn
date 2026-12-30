//! Players of two proxies of one game instance see each other
//! ([ADR-0402](../../../../docs/adr/ADR-0402-players-of-other-proxies.md)).

use crate::common::clock;
use crate::common::clock::hurry;
use orewyn::clock::SystemClock;
use std::net::SocketAddr;
use std::time::Duration;

use orewyn::net::link::{InstanceName, Role, certs};
use orewyn::tools::testclient::{LoginOutcome, Other, TestClient};
use uuid::Uuid;

use super::messages::{WAIT, cluster_of, proxy_before};
use crate::common::worlds::others_until;

/// A client in play, and its own entity ID.
async fn join(address: SocketAddr, name: &str) -> (TestClient, i32) {
    // A game instance that just started takes no identity for a few seconds.
    let started = clock::now();
    loop {
        let mut client = TestClient::connect(address).await.unwrap();
        if let LoginOutcome::Finished(_) = client.login(name, |_, _| {}).await.unwrap() {
            client.configure(None).await.unwrap();
            let joined = client.join().await.unwrap();
            return (client, joined.entity_id);
        }
        assert!(clock::since(started) < WAIT, "the login is refused");
        clock::sleep(Duration::from_millis(500)).await;
    }
}

/// The UUID and entity ID of `name`, if the client has both its tab list entry
/// and its entity.
fn find(seen: &[Other], name: &str) -> Option<(Uuid, i32)> {
    let listed = seen.iter().find_map(|o| match o {
        Other::Listed {
            uuid,
            name: Some(listed),
            ..
        } if listed == name => Some(*uuid),
        _ => None,
    })?;
    let entity = seen.iter().find_map(|o| match o {
        Other::Spawned { id, uuid, .. } if *uuid == listed => Some(*id),
        _ => None,
    })?;
    Some((listed, entity))
}

/// Waits until the client is shown `name`, and returns their UUID and entity ID.
async fn shown(client: &mut TestClient, name: &str) -> (Uuid, i32) {
    let got = others_until(client, |got| find(got, name).is_some()).await;
    find(&got, name).unwrap_or_else(|| panic!("{name} is not shown: {got:?}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn players_of_two_proxies_of_a_game_instance_see_each_other() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    let (mut games, first) = cluster_of(dir.path(), &[""]).await;
    let name: InstanceName = "proxy-2".parse().unwrap();
    certs::issue(dir.path(), &name, Role::Proxy, 1, &SystemClock).unwrap();
    let address = games[0].local_addr();
    let second = proxy_before(dir.path(), "proxy-2", "game-1", address).await;

    let (mut alex, alex_own) = join(first.local_addr(), "alex").await;
    let (mut steve, steve_own) = join(second.local_addr(), "steve").await;
    let (steve_uuid, steve_on_first) = shown(&mut alex, "steve").await;
    let (_, alex_on_second) = shown(&mut steve, "alex").await;
    // Each proxy numbers the entities of its own clients.
    assert_ne!(steve_on_first, alex_own);
    assert_ne!(alex_on_second, steve_own);

    drop(steve);
    let unlisted = Other::Unlisted(vec![steve_uuid]);
    let removed = Other::Removed(vec![steve_on_first]);
    let gone = |got: &[Other]| got.contains(&unlisted) && got.contains(&removed);
    let left = others_until(&mut alex, gone).await;
    assert!(left.contains(&unlisted), "{left:?}");
    assert!(left.contains(&removed), "{left:?}");

    // A later stay of the same player is shown again.
    let (_steve, _) = join(second.local_addr(), "steve").await;
    shown(&mut alex, "steve").await;

    first.shutdown().await;
    second.shutdown().await;
    games.remove(0).shutdown().await;
}
