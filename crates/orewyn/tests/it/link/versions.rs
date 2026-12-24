//! Two protocol versions interoperate, so instances upgrade one at a time.
//!
//! No release has a second version yet, so this test builds one: version 2 of
//! a `hello` message adds a field that version 1 does not know.

#![allow(clippy::unwrap_used, reason = "tests")]

use crate::link::common;

use common::{Cluster, listener, open};
use orewyn::net::link::{Limits, LinkError, Role, Version};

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
        let listener = listener(&game, accepter, Limits::default()).await;
        let (dialed, accepted) = open(&listener, &proxy, &game, dialer, Limits::default()).await;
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
async fn versions_two_apart_are_refused_on_both_sides() {
    let cluster = Cluster::new();
    let game = cluster.identity("game-1", Role::Game);
    let proxy = cluster.identity("proxy-1", Role::Proxy);
    let listener = listener(&game, 3, Limits::default()).await;
    let (dialed, accepted) = open(&listener, &proxy, &game, 1, Limits::default()).await;
    assert!(matches!(
        dialed,
        Err(LinkError::Version { ours: 1, theirs: 3 })
    ));
    assert!(matches!(
        accepted,
        Err(LinkError::Version { ours: 3, theirs: 1 })
    ));
}
