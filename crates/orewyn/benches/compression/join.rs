//! What the edge does for a join at view distance 32, without the building of the frames:
//! queueing 4 225 chunks and taking them in batches, and writing those batches to a socket.

use std::sync::Arc;

use criterion::{BatchSize, Criterion};
use orewyn::edge::ChunkQueue;
use orewyn::net::{Connection, ConnectionConfig};
use orewyn_shared::world::{Chunk, ChunkPos, Dimension, Formats, Strategy};
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};

const RADIUS: i32 = 32;
const BATCH: usize = 64;
/// The bytes of one compressed chunk frame, about.
const FRAME: usize = 4_096;

fn view() -> Vec<Arc<Chunk>> {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    let side = -RADIUS..=RADIUS;
    side.clone()
        .flat_map(|x| side.clone().map(move |z| ChunkPos { x, z }))
        .map(|pos| Arc::new(Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0)))
        .collect()
}

pub fn queueing(c: &mut Criterion) {
    let chunks = view();
    let mut group = c.benchmark_group("join");
    group.sample_size(10);
    group.bench_function("queue-view-32", |b| {
        b.iter_batched(
            || chunks.clone(),
            |chunks| {
                let mut queue = ChunkQueue::default();
                for chunk in chunks {
                    queue.push(chunk);
                }
                while !queue.is_empty() {
                    for _ in 0..BATCH {
                        drop(queue.pop());
                    }
                }
            },
            BatchSize::LargeInput,
        );
    });
    group.finish();
}

/// A connection whose peer reads and drops everything.
async fn drained() -> Connection {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let mut client = TcpStream::connect(address).await.unwrap();
    let (stream, peer) = listener.accept().await.unwrap();
    tokio::spawn(async move {
        let mut sink = vec![0; 1 << 20];
        while client.read(&mut sink).await.unwrap() > 0 {}
    });
    Connection::new(stream, peer, ConnectionConfig::default())
}

pub fn writing(c: &mut Criterion) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut connection = runtime.block_on(drained());
    let frame = vec![7; FRAME];
    let batches = view().len().div_ceil(BATCH);
    let mut group = c.benchmark_group("join");
    group.sample_size(20);
    for (name, reserved) in [("write-view-32-grown", 0), ("write-view-32-reserved", 1)] {
        group.bench_function(name, |b| {
            b.iter(|| {
                runtime.block_on(async {
                    for _ in 0..batches {
                        connection.reserve(reserved * BATCH * FRAME);
                        for _ in 0..BATCH {
                            connection.queue_encoded(&frame);
                        }
                        connection.flush().await.unwrap();
                    }
                });
            });
        });
    }
    group.finish();
}
