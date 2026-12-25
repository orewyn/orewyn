//! Frames survive the trip between two connections, with and without
//! compression and encryption, and bad frames fail with an error.

#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use orewyn::net::{Connection, ConnectionConfig, NetError, StreamKey, StreamKeys};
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

fn keys() -> (StreamKeys, StreamKeys) {
    let one = StreamKey {
        key: [7; 16],
        iv: [1; 16],
    };
    let two = StreamKey {
        key: [9; 16],
        iv: [2; 16],
    };
    (
        StreamKeys {
            outbound: one.clone(),
            inbound: two.clone(),
        },
        StreamKeys {
            outbound: two,
            inbound: one,
        },
    )
}

#[tokio::test]
async fn queued_frames_leave_in_order_with_one_flush() {
    let (mut a, mut b) = pair().await;
    let (ka, kb) = keys();
    a.enable_compression(64);
    b.enable_compression(64);
    a.enable_encryption(&ka);
    b.enable_encryption(&kb);
    // A frame built once, as for a packet that many clients get.
    let shared = orewyn::net::frame::encode(&[0x55; 500], Some(64));
    for p in payloads() {
        a.queue_frame(&p);
        a.queue_encoded(&shared);
    }
    a.flush().await.unwrap();
    for p in payloads() {
        assert_eq!(b.read_frame().await.unwrap(), p);
        assert_eq!(b.read_frame().await.unwrap(), vec![0x55; 500]);
    }
    // Nothing is left over: the next frame is the next one written.
    a.flush().await.unwrap();
    a.write_frame(&[1, 2, 3]).await.unwrap();
    assert_eq!(b.read_frame().await.unwrap(), vec![1, 2, 3]);
}

#[tokio::test]
async fn a_connection_refuses_frames_over_its_limit() {
    let (mut a, mut b) = pair().await;
    b.set_frame_limit(16);
    a.write_frame(&[1; 16]).await.unwrap();
    assert_eq!(b.read_frame().await.unwrap(), vec![1; 16]);
    a.write_frame(&[1; 17]).await.unwrap();
    assert!(matches!(
        b.read_frame().await,
        Err(NetError::FrameTooLong { len: 17, max: 16 })
    ));
}

#[tokio::test]
async fn shutdown_sends_the_frames_that_wait() {
    let (mut a, mut b) = pair().await;
    a.queue_frame(&[4, 5, 6]);
    a.shutdown().await;
    assert_eq!(b.read_frame().await.unwrap(), vec![4, 5, 6]);
    assert!(matches!(b.read_frame().await, Err(NetError::Closed)));
}

#[tokio::test]
async fn frames_that_arrived_together_are_taken_without_waiting() {
    let (mut a, mut b) = pair().await;
    assert_eq!(b.buffered_frame().unwrap(), None);
    for n in 1..=3 {
        a.queue_frame(&[n; 5]);
    }
    a.flush().await.unwrap();
    assert_eq!(b.read_frame().await.unwrap(), vec![1; 5]);
    assert_eq!(b.buffered_frame().unwrap(), Some(vec![2; 5]));
    assert_eq!(b.buffered_frame().unwrap(), Some(vec![3; 5]));
    assert_eq!(b.buffered_frame().unwrap(), None);
}

/// A write that was given up may have sent a part of its bytes: writing them
/// again would corrupt the stream.
#[tokio::test]
async fn a_dropped_flush_is_not_written_again() {
    let (mut a, _b) = pair().await;
    // More than the socket buffers hold, and nobody reads.
    for _ in 0..16 {
        a.queue_frame(&vec![1; 1 << 20]);
    }
    let dropped = tokio::time::timeout(std::time::Duration::from_millis(100), a.flush()).await;
    assert!(dropped.is_err(), "the write ended");
    a.queue_frame(&[2]);
    assert!(matches!(a.flush().await, Err(NetError::Closed)));
    assert_eq!(a.queued(), 0);
}
