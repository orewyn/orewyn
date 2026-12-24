//! The places of the RCON listener that one address may hold before the
//! password.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests fail loudly"
)]

use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use tokio::net::TcpSocket;

use crate::common;
use crate::common::rcon::Rcon;

/// Pending places of one address.
const SHARE: usize = 4;
/// Longer than the login timeout of the listener.
const PAST_LOGIN: Duration = Duration::from_secs(15);

/// `count` connections that say nothing.
async fn silent(addr: SocketAddr, count: usize) -> Vec<Rcon> {
    let mut held = Vec::new();
    for _ in 0..count {
        held.push(Rcon::connect(addr).await);
    }
    held
}

/// Whether the next connection of this address is closed.
async fn refused(addr: SocketAddr) -> bool {
    let mut over = Rcon::connect(addr).await;
    let closed = tokio::time::timeout(Duration::from_secs(5), over.closed()).await;
    closed == Ok(true)
}

#[tokio::test]
async fn one_address_has_only_a_share_of_the_pending_places() {
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"hunter2-planted\"\n";
    let instance = common::start(&format!("online-mode = false\n{rcon}")).await;
    let addr = instance.rcon_addr().expect("RCON is on");

    // A login gives its place back: more than a share of admins connect.
    let mut admins = Vec::new();
    for _ in 0..=SHARE {
        let mut admin = Rcon::connect(addr).await;
        assert!(admin.login("hunter2-planted").await.unwrap());
        admins.push(admin);
    }
    // So does a refused one. Fewer than the wrong passwords that lock an address.
    let mut held = silent(addr, SHARE - 1).await;
    for _ in 0..2 {
        let mut wrong = Rcon::connect(addr).await;
        assert!(!wrong.login("wrong-password").await.unwrap());
    }
    held.extend(silent(addr, 1).await);
    assert!(refused(addr).await, "one over the share");
    let socket = TcpSocket::new_v4().unwrap();
    socket
        .bind((Ipv4Addr::new(127, 0, 0, 2), 0).into())
        .unwrap();
    let mut other = Rcon::from(socket.connect(addr).await.unwrap());
    assert!(other.login("hunter2-planted").await.unwrap());

    // So does a login that times out.
    for stream in &mut held {
        let closed = tokio::time::timeout(PAST_LOGIN, stream.closed()).await;
        assert_eq!(closed, Ok(true), "the login timed out");
    }
    let _held = silent(addr, SHARE).await;
    assert!(refused(addr).await, "all of the share came back");
}
