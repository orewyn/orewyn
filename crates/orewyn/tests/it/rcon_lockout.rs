//! Wrong RCON passwords from loopback slow each other down and never keep the
//! right one out.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests fail loudly"
)]

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use crate::common;
use crate::common::rcon::Rcon;

const RIGHT: &str = "hunter2-planted";

/// How long a login took, after checking whether it was let in.
async fn login(addr: SocketAddr, password: &str) -> Duration {
    let mut client = Rcon::connect(addr).await;
    let start = Instant::now();
    assert_eq!(client.login(password).await.unwrap(), password == RIGHT);
    start.elapsed()
}

#[tokio::test]
async fn the_right_password_gets_in_from_loopback_after_wrong_ones() {
    let rcon = format!("[rcon]\nenabled = true\nport = 0\npassword = \"{RIGHT}\"\n");
    let instance = common::start(&format!("online-mode = false\n{rcon}")).await;
    let addr = instance.rcon_addr().expect("RCON is on");

    for _ in 0..5 {
        login(addr, "wrong-password").await;
    }
    let held_back = login(addr, "wrong-password").await;
    assert!(held_back >= Duration::from_secs(1), "{held_back:?}");

    // Another wrong one is waiting for its answer while the admin logs in.
    let waiting = tokio::spawn(login(addr, "wrong-password"));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(login(addr, RIGHT).await < Duration::from_secs(1));
    assert!(!waiting.is_finished());
    waiting.await.unwrap();

    // The right password cleared the count.
    assert!(login(addr, "wrong-password").await < Duration::from_secs(1));
}
