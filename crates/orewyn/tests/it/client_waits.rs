//! A wait of the test client that runs out leaves its connection whole.

#![allow(clippy::unwrap_used, reason = "tests")]

use std::time::Duration;

use orewyn::net::{Connection, ConnectionConfig};
use orewyn::protocol::generated::play::clientbound::{CookieRequest, StoreCookie};
use orewyn::protocol::{Identifier, Packet, PrefixedBytes, write_varint};
use orewyn::tools::testclient::TestClient;
use tokio::net::TcpListener;

/// The largest cookie, asked for so often that the answers, 20 MB, do not fit
/// into the buffers of a socket: a write of the client has to wait.
const COOKIE: usize = 5120;
const ASKS: usize = 4000;
/// How long the client waits, and how much longer the instance reads nothing.
const WAIT: Duration = Duration::from_millis(100);
const BUSY: Duration = Duration::from_secs(1);

fn payload<P: Packet>(packet: &P) -> Vec<u8> {
    let mut payload = Vec::new();
    write_varint(&mut payload, P::ID);
    packet.encode(&mut payload);
    payload
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wait_that_runs_out_while_the_client_answers_keeps_the_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let instance = tokio::spawn(async move {
        let (stream, peer) = listener.accept().await.unwrap();
        let mut link = Connection::new(stream, peer, ConnectionConfig::default());
        let key = Identifier::new("test:cookie").unwrap();
        link.queue_frame(&payload(&StoreCookie {
            key: key.clone(),
            payload: PrefixedBytes::new(vec![0; COOKIE]).unwrap(),
        }));
        let ask = payload(&CookieRequest { key });
        for _ in 0..ASKS {
            link.queue_frame(&ask);
        }
        link.flush().await.unwrap();
        tokio::time::sleep(BUSY).await;
        // Every answer, and the command after them.
        for _ in 0..=ASKS {
            link.read_frame().await.unwrap();
        }
    });

    let mut client = TestClient::connect(address).await.unwrap();
    while client.next_seen(WAIT).await.unwrap().is_some() {}
    client.command("list").await.unwrap();
    instance.await.unwrap();
}
