//! Frames survive the trip between two connections, with and without
//! compression and encryption, and bad frames fail with an error.

#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use loam_net::{Connection, ConnectionConfig, NetError, StreamKey, StreamKeys};
use tokio::io::AsyncWriteExt;
use tokio::net::{TcpListener, TcpStream};

async fn pair() -> (Connection, Connection) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let client = TcpStream::connect(addr).await.unwrap();
    let (server, peer) = listener.accept().await.unwrap();
    let local = client.local_addr().unwrap();
    (
        Connection::new(server, peer, ConnectionConfig::default()),
        Connection::new(client, local, ConnectionConfig::default()),
    )
}

fn payloads() -> Vec<Vec<u8>> {
    vec![
        vec![0x00],
        vec![0x2a; 10],
        (0..=255u8).cycle().take(70_000).collect(),
    ]
}

async fn exchange(a: &mut Connection, b: &mut Connection) {
    for p in payloads() {
        a.write_frame(&p).await.unwrap();
        assert_eq!(b.read_frame().await.unwrap(), p);
        b.write_frame(&p).await.unwrap();
        assert_eq!(a.read_frame().await.unwrap(), p);
    }
}

#[tokio::test]
async fn plain_frames_round_trip() {
    let (mut a, mut b) = pair().await;
    exchange(&mut a, &mut b).await;
}

#[tokio::test]
async fn compressed_and_encrypted_frames_round_trip() {
    let (mut a, mut b) = pair().await;
    let one = StreamKey {
        key: [7; 16],
        iv: [1; 16],
    };
    let two = StreamKey {
        key: [9; 16],
        iv: [2; 16],
    };
    a.enable_compression(64);
    b.enable_compression(64);
    a.enable_encryption(&StreamKeys {
        outbound: one.clone(),
        inbound: two.clone(),
    });
    b.enable_encryption(&StreamKeys {
        outbound: two,
        inbound: one,
    });
    exchange(&mut a, &mut b).await;
}

#[tokio::test]
async fn frame_over_the_limit_fails() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut raw = TcpStream::connect(listener.local_addr().unwrap())
        .await
        .unwrap();
    let (server, peer) = listener.accept().await.unwrap();
    let mut conn = Connection::new(server, peer, ConnectionConfig::default());
    // A 4-byte length prefix: more than the 3 bytes a frame length may use.
    raw.write_all(&[0xff, 0xff, 0xff, 0x7f]).await.unwrap();
    assert!(matches!(conn.read_frame().await, Err(NetError::BadLength)));
}

#[tokio::test]
async fn closed_peer_is_reported() {
    let (mut a, b) = pair().await;
    drop(b);
    assert!(matches!(
        a.read_frame().await,
        Err(NetError::Closed | NetError::Io(_))
    ));
}
