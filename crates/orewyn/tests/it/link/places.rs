//! The places of a listener for connections that are still in the handshake.

#![allow(clippy::unwrap_used, reason = "tests")]

use std::net::SocketAddr;
use std::time::Duration;

use orewyn::net::link::{Limits, Role, connect};
use tokio::io::AsyncReadExt as _;
use tokio::net::{TcpSocket, TcpStream};

use crate::link::common::{Cluster, listener, speaking};

/// A connection from `from` that sends nothing.
async fn silent(from: &str, to: SocketAddr) -> TcpStream {
    let socket = TcpSocket::new_v4().unwrap();
    socket.bind(format!("{from}:0").parse().unwrap()).unwrap();
    socket.connect(to).await.unwrap()
}

#[tokio::test]
async fn silent_sockets_of_one_address_leave_places_for_others() {
    let cluster = Cluster::new();
    let game = cluster.identity("game-1", Role::Game);
    let proxy = cluster.identity("proxy-1", Role::Proxy);
    let listener = listener(&game, speaking(1), Limits::default()).await;
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok(incoming) = listener.accept().await {
            tokio::spawn(incoming.handshake());
        }
    });

    let mut held = Vec::new();
    for _ in 0..Limits::default().max_pending {
        held.push(silent("127.0.0.2", addr).await);
    }

    // Well under the handshake time limit, which would free the places.
    let limits = Limits {
        handshake_timeout: Duration::from_secs(5),
        ..Limits::default()
    };
    let dialed = connect(addr, &proxy, game.name(), game.role(), speaking(1), limits).await;
    assert!(dialed.is_ok(), "{:?}", dialed.err());

    // One over the share is closed at once.
    let mut excess = held.pop().unwrap();
    let read = tokio::time::timeout(Duration::from_secs(5), excess.read(&mut [0; 1])).await;
    assert!(matches!(read, Ok(Ok(0) | Err(_))), "{read:?}");
}
