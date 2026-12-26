//! A peer cannot fill the log: not before login, and not through a full queue
//! ([security standards](../../../../../docs/design/security.md)).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::model::{
    ClientInfo, ConnectionInfo, LoginRequest, PlayerProfile, StatusRequest, StatusView, Text,
    edge_channel,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use uuid::Uuid;

use crate::common;

#[tokio::test]
async fn bad_handshakes_give_no_info_line() {
    common::logs::capture();
    let instance = common::start("online-mode = false").await;
    let start = common::logs::lines().len();
    for _ in 0..100 {
        let mut peer = TcpStream::connect(instance.local_addr()).await.unwrap();
        // A frame of one byte that holds no packet of the handshake.
        peer.write_all(&[1, 0x7f]).await.unwrap();
        // The instance closes; a reset is as good as an end.
        let _ = peer.read_to_end(&mut Vec::new()).await;
    }
    // The line of a connection is written after it closes.
    tokio::time::sleep(Duration::from_millis(500)).await;
    let lines = common::logs::lines().split_off(start);
    assert!(
        !lines.iter().any(|l| l.contains("connection failed")),
        "{lines:#?}"
    );
    instance.shutdown().await;
}

fn connection() -> ConnectionInfo {
    ConnectionInfo {
        protocol: 0,
        host: String::new(),
        port: 0,
        remote_ip: [127, 0, 0, 1].into(),
        client: ClientInfo::default(),
        operator: 0,
    }
}

#[tokio::test]
async fn a_full_queue_is_logged_once() {
    common::logs::capture();
    // No places at all and no reader, so every request finds the queue full.
    let (link, _events) = edge_channel(16, 0, Duration::from_secs(1));
    for _ in 0..100 {
        link.status(StatusRequest {
            connection: connection(),
            online: 0,
            defaults: StatusView {
                motd: Text::plain(""),
                version_name: String::new(),
                protocol: 0,
                online: 0,
                max: 0,
                sample: Vec::new(),
                favicon: None,
            },
        })
        .await;
        link.login(LoginRequest {
            profile: PlayerProfile {
                uuid: Uuid::nil(),
                name: "Flood".to_owned(),
            },
            connection: connection(),
            cookies: Vec::new(),
        })
        .await;
    }
    let lines = common::logs::lines();
    for part in ["the status queue is full", "the login queue is full"] {
        let count = lines.iter().filter(|l| l.contains(part)).count();
        assert_eq!(count, 1, "{part}: {lines:#?}");
    }
}
