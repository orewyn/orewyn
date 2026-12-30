//! A login waits longer than a status ping for the kernel.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn_model::clock::sleep_blocking;
use std::time::Duration;

use orewyn_model::model::{
    ConnectionInfo, LoginDecision, LoginRequest, PlayerProfile, edge_channel,
};

#[test]
fn a_login_survives_a_tick_that_is_later_than_the_status_wait() {
    let status_wait = Duration::from_millis(5);
    let (link, events) = edge_channel(4, 4, status_wait);
    let kernel = std::thread::spawn(move || {
        sleep_blocking(Duration::from_millis(100));
        for login in events.drain_login(1) {
            login.reply.send(LoginDecision::Allow).unwrap();
        }
    });
    let request = LoginRequest {
        profile: PlayerProfile {
            uuid: uuid::Uuid::nil(),
            name: "Ann".to_owned(),
        },
        connection: ConnectionInfo {
            protocol: 0,
            host: "localhost".to_owned(),
            port: 25565,
            remote_ip: std::net::Ipv4Addr::LOCALHOST.into(),
            client: orewyn_model::model::ClientInfo::default(),
            operator: 0,
        },
        cookies: Vec::new(),
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let decision = runtime.block_on(link.login(request));
    assert_eq!(decision, LoginDecision::Allow);
    kernel.join().unwrap();
}
