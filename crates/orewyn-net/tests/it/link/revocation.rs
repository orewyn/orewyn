//! A revoked certificate opens no link and ends the ones that are open.

use std::path::Path;
use std::time::Duration;

use crate::link::common::{Cluster, listener, open, speaking};
use orewyn_model::clock::SystemClock;
use orewyn_net::link::{Identity, InstanceName, Limits, LinkError, Role, certs};

fn name(name: &str) -> InstanceName {
    name.parse().unwrap()
}

/// Whether `proxy` gets a link to `game`, as both sides see it.
async fn links(game: &Identity, proxy: &Identity) -> bool {
    let listener = listener(game, speaking(1), Limits::default()).await;
    let (dialed, accepted) = open(&listener, proxy, game, speaking(1), Limits::default()).await;
    assert_eq!(dialed.is_ok(), accepted.is_ok());
    dialed.is_ok()
}

#[tokio::test]
async fn a_revoked_certificate_opens_no_link_and_a_new_one_does() {
    let cluster = Cluster::new();
    let dir = cluster.0.path();
    let old_game = cluster.identity("game-1", Role::Game);
    let old_proxy = cluster.identity("proxy-1", Role::Proxy);
    cluster.identity("proxy-2", Role::Proxy);
    let kept = |name_: &str| Identity::load(dir, &name(name_)).unwrap();
    // As an instance that started before the revocation holds it.
    certs::revoke(dir, &name("proxy-1"), &SystemClock).unwrap();
    let game = kept("game-1");
    assert!(!links(&game, &old_proxy).await, "a revoked dialer");
    assert!(links(&game, &kept("proxy-2")).await, "another instance");
    let new_proxy = cluster.identity("proxy-1", Role::Proxy);
    assert!(links(&game, &new_proxy).await, "a new certificate");

    certs::revoke(dir, &name("game-1"), &SystemClock).unwrap();
    assert!(
        !links(&old_game, &kept("proxy-2")).await,
        "a revoked listener"
    );
    // The second list still holds the first revocation.
    let game = cluster.identity("game-1", Role::Game);
    assert!(!links(&game, &old_proxy).await);
    assert!(links(&game, &new_proxy).await);
}

#[tokio::test]
async fn an_open_link_ends_when_its_peer_is_revoked() {
    let cluster = Cluster::new();
    let dir = cluster.0.path();
    let game = cluster.identity("game-1", Role::Game);
    let proxy = cluster.identity("proxy-1", Role::Proxy);
    let other = cluster.identity("proxy-2", Role::Proxy);
    let follow = tokio::spawn(game.follow_revocations(Duration::from_millis(20)));
    let listener = listener(&game, speaking(1), Limits::default()).await;
    let (dialed, accepted) = open(&listener, &proxy, &game, speaking(1), Limits::default()).await;
    let (_proxy_send, mut proxy_receive) = dialed.unwrap().split();
    let (game_send, mut game_receive) = accepted.unwrap().split();
    let (dialed, accepted) = open(&listener, &other, &game, speaking(1), Limits::default()).await;
    let (other_send, _other_receive) = dialed.unwrap().split();
    let (_to_other, mut from_other) = accepted.unwrap().split();

    certs::revoke(dir, &name("proxy-1"), &SystemClock).unwrap();

    let ended = tokio::time::timeout(Duration::from_secs(10), game_receive.recv())
        .await
        .unwrap();
    assert!(matches!(ended, Err(LinkError::PeerRefused(_))), "{ended:?}");
    // The other side sees the socket close.
    let closed = tokio::time::timeout(Duration::from_secs(10), proxy_receive.recv())
        .await
        .unwrap();
    assert!(!matches!(closed, Ok(Some(_))));
    assert!(game_send.send(vec![1]).await.is_err());
    other_send.send(vec![2]).await.unwrap();
    assert_eq!(from_other.recv().await.unwrap(), Some(vec![2].into()));

    // A list that goes away, or is broken, takes nothing back.
    for broken in [None, Some("not a list")] {
        match broken {
            None => std::fs::remove_file(dir.join("crl.pem")).unwrap(),
            Some(text) => std::fs::write(dir.join("crl.pem"), text).unwrap(),
        }
        orewyn_model::clock::sleep(Duration::from_millis(100)).await;
        let (_, accepted) = open(&listener, &proxy, &game, speaking(1), Limits::default()).await;
        assert!(accepted.is_err());
    }
    follow.abort();
}

/// Why `game-1` of `dir` does not load.
fn refusal(dir: &Path) -> String {
    match Identity::load(dir, &name("game-1")) {
        Err(LinkError::RevocationList(why)) => why,
        other => panic!("{:?}", other.map(|_| "loaded")),
    }
}

#[test]
fn a_list_that_cannot_be_checked_stops_the_load() {
    let cluster = Cluster::new();
    let dir = cluster.0.path();
    cluster.identity("game-1", Role::Game);
    cluster.identity("proxy-1", Role::Proxy);
    certs::revoke(dir, &name("proxy-1"), &SystemClock).unwrap();
    let crl = dir.join("crl.pem");
    let good = std::fs::read_to_string(&crl).unwrap();

    // One character of the signature, at the end of the last line.
    let at = good.find("\n-----END").unwrap() - 6;
    let mut changed = good.into_bytes();
    changed[at] = if changed[at] == b'A' { b'B' } else { b'A' };
    std::fs::write(&crl, changed).unwrap();
    assert!(refusal(dir).contains("crl.pem"));

    let another = Cluster::new();
    another.identity("proxy-1", Role::Proxy);
    certs::revoke(another.0.path(), &name("proxy-1"), &SystemClock).unwrap();
    std::fs::copy(another.0.path().join("crl.pem"), &crl).unwrap();
    assert!(refusal(dir).contains("did not sign"));

    for text in ["", "not a list"] {
        std::fs::write(&crl, text).unwrap();
        refusal(dir);
    }
    std::fs::write(&crl, "x".repeat(2 * 1024 * 1024)).unwrap();
    assert!(refusal(dir).contains("over 1 MiB"));
    // Nor does `revoke` build on it.
    assert!(certs::revoke(dir, &name("game-1"), &SystemClock).is_err());

    std::fs::remove_file(&crl).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.join("nowhere"), &crl).unwrap();
        refusal(dir);
    }
}
