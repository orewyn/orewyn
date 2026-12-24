//! The client answers a finished chunk batch once, at the rate it was told to ask for.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use orewyn::net::{Connection, ConnectionConfig};
use orewyn::protocol::generated::play::clientbound::ChunkBatchFinished;
use orewyn::protocol::generated::play::serverbound::ChunkBatchReceived;
use orewyn::protocol::{Encode as _, Packet as _, VarInt, write_varint};
use orewyn::tools::testclient::TestClient;
use tokio::net::TcpListener;

/// The answers to one finished batch, sent to a client that pumps with `rate`.
async fn answers(rate: Option<f32>) -> Vec<Vec<u8>> {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut client = TestClient::connect(listener.local_addr().unwrap())
        .await
        .unwrap();
    if let Some(rate) = rate {
        client.set_chunk_rate(rate);
    }
    let (stream, peer) = listener.accept().await.unwrap();
    let mut server = Connection::new(stream, peer, ConnectionConfig::default());
    let mut frame = Vec::new();
    write_varint(&mut frame, ChunkBatchFinished::ID);
    ChunkBatchFinished {
        batch_size: VarInt(1),
    }
    .encode(&mut frame);
    server.write_frame(&frame).await.unwrap();
    client
        .pump_play(Instant::now() + Duration::from_millis(300))
        .await
        .unwrap();
    drop(client);
    let mut got = Vec::new();
    while let Ok(f) = server.read_frame().await {
        got.push(f);
    }
    got
}

fn answer(rate: f32) -> Vec<u8> {
    let mut frame = Vec::new();
    write_varint(&mut frame, ChunkBatchReceived::ID);
    ChunkBatchReceived {
        chunks_per_tick: rate,
    }
    .encode(&mut frame);
    frame
}

#[tokio::test]
async fn a_finished_batch_is_answered_once() {
    assert_eq!(answers(None).await, vec![answer(9.0)]);
}

#[tokio::test]
async fn the_answer_asks_for_the_set_rate() {
    assert_eq!(answers(Some(64.0)).await, vec![answer(64.0)]);
}
