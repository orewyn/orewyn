//! Instances whose version ranges overlap interoperate, so instances upgrade
//! one at a time.
//!
//! No release has a second version yet, so this test builds one: version 2 of
//! a `hello` message adds a field that version 1 does not know.

#![allow(clippy::unwrap_used, reason = "tests")]

use crate::link::common;

use common::{Cluster, listener, open, range, speaking};
use orewyn::net::link::{Limits, Link, LinkError, Role, Version, Versions};

#[derive(Debug, PartialEq)]
struct Hello {
    name: String,
    /// Added in version 2.
    level: u8,
}

fn encode(hello: &Hello, version: Version) -> Vec<u8> {
    let mut out = Vec::new();
    if version >= Version(2) {
        out.push(hello.level);
    }
    out.extend_from_slice(hello.name.as_bytes());
    out
}

fn decode(bytes: &[u8], version: Version) -> Hello {
    let (level, name) = if version >= Version(2) {
        bytes.split_first().map(|(l, rest)| (*l, rest)).unwrap()
    } else {
        (0, bytes)
    };
    Hello {
        name: String::from_utf8(name.to_vec()).unwrap(),
        level,
    }
}

#[tokio::test]
async fn the_current_and_previous_version_interoperate() {
    let cluster = Cluster::new();
    let game = cluster.identity("game-1", Role::Game);
    let proxy = cluster.identity("proxy-1", Role::Proxy);
    // Old proxy and new game, then new proxy and old game, then both new.
    for (dialer, accepter, used) in [(1, 2, 1), (2, 1, 1), (2, 2, 2)] {
        let listener = listener(&game, speaking(accepter), Limits::default()).await;
        let (dialed, accepted) = open(
            &listener,
            &proxy,
            &game,
            speaking(dialer),
            Limits::default(),
        )
        .await;
        let (dialed, accepted) = (dialed.unwrap(), accepted.unwrap());
        assert_eq!(dialed.version(), Version(used));
        assert_eq!(accepted.version(), Version(used));
        let hello = Hello {
            name: "Ada".to_owned(),
            level: 3,
        };
        let seen = Hello {
            level: if used == 1 { 0 } else { 3 },
            name: "Ada".to_owned(),
        };
        let ((tx_a, mut rx_a), (tx_b, mut rx_b)) = (dialed.split(), accepted.split());
        tx_a.send(encode(&hello, Version(used))).await.unwrap();
        tx_b.send(encode(&hello, Version(used))).await.unwrap();
        for rx in [&mut rx_a, &mut rx_b] {
            let bytes = rx.recv().await.unwrap().unwrap();
            assert_eq!(decode(&bytes, Version(used)), seen);
        }
    }
}

#[tokio::test]
async fn every_version_back_to_the_oldest_interoperates() {
    let cluster = Cluster::new();
    let game = cluster.identity("game-1", Role::Game);
    let proxy = cluster.identity("proxy-1", Role::Proxy);
    // Two versions apart, in both directions.
    for (dialer, accepter) in [(range(1, 3), range(1, 1)), (range(1, 1), range(1, 3))] {
        let listener = listener(&game, accepter, Limits::default()).await;
        let (dialed, accepted) = open(&listener, &proxy, &game, dialer, Limits::default()).await;
        assert_eq!(dialed.unwrap().version(), Version(1));
        assert_eq!(accepted.unwrap().version(), Version(1));
    }
}

#[tokio::test]
async fn ranges_without_overlap_are_refused_on_both_sides() {
    let cluster = Cluster::new();
    let game = cluster.identity("game-1", Role::Game);
    let proxy = cluster.identity("proxy-1", Role::Proxy);
    for (dialer, accepter) in [(range(1, 1), range(2, 3)), (range(2, 3), range(1, 1))] {
        let listener = listener(&game, accepter, Limits::default()).await;
        let (dialed, accepted) = open(&listener, &proxy, &game, dialer, Limits::default()).await;
        assert!(refused(dialed, dialer, accepter));
        assert!(refused(accepted, accepter, dialer));
    }
}

/// Whether `link` failed with an error that names both ranges.
fn refused(link: Result<Link, LinkError>, we: Versions, they: Versions) -> bool {
    let Err(error) = link else { return false };
    let text = error.to_string();
    matches!(error, LinkError::Version { ours, theirs } if ours == we && theirs == they)
        && text.contains(&we.to_string())
        && text.contains(&they.to_string())
}
