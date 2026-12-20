//! Encode and decode of a full chunk packet, built like one from the vanilla
//! server, and of the largest play packets of other kinds that the
//! generated strategies make, from a fixed seed so every run measures the
//! same packets.

#![allow(missing_docs, clippy::unwrap_used, reason = "benchmark harness")]

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use loam_protocol::Packet as _;
use loam_protocol::generated::play;
use proptest::strategy::{Strategy, ValueTree};
use proptest::test_runner::TestRunner;

/// How many packets to generate, and how many of the largest to measure.
const GENERATED: usize = 2_000;
const MEASURED: usize = 5;

fn largest() -> Vec<(play::Clientbound, Vec<u8>)> {
    let mut runner = TestRunner::deterministic();
    let strategy = play::Clientbound::strategy();
    let mut packets: Vec<_> = (0..GENERATED)
        .map(|_| {
            let p = strategy.new_tree(&mut runner).unwrap().current();
            let mut body = Vec::new();
            p.encode_body(&mut body);
            (p, body)
        })
        .collect();
    packets.sort_by_key(|(_, body)| std::cmp::Reverse(body.len()));
    let mut seen = Vec::new();
    packets.retain(|(p, _)| {
        let new = !seen.contains(&p.name());
        seen.push(p.name());
        new
    });
    packets.truncate(MEASURED);
    packets.insert(0, chunk());
    packets
}

/// A `level_chunk_with_light` the size of one vanilla sends: three
/// heightmaps of 37 longs, 12 KiB of sections, and 26 sky light arrays.
fn chunk() -> (play::Clientbound, Vec<u8>) {
    let varint = |out: &mut Vec<u8>, v: i32| loam_protocol::write_varint(out, v);
    let mut body = Vec::new();
    body.extend_from_slice(&3i32.to_be_bytes());
    body.extend_from_slice(&(-7i32).to_be_bytes());
    varint(&mut body, 3);
    for kind in [1, 4, 5] {
        varint(&mut body, kind);
        varint(&mut body, 37);
        for i in 0..37u64 {
            body.extend_from_slice(&(i.wrapping_mul(0x9e37_79b9_7f4a_7c15)).to_be_bytes());
        }
    }
    let sections: Vec<u8> = (0..12_288u32)
        .map(|i| u8::try_from(i % 251).unwrap())
        .collect();
    varint(&mut body, i32::try_from(sections.len()).unwrap());
    body.extend_from_slice(&sections);
    varint(&mut body, 0);
    for mask in [
        [0xff, 0xff, 0xff, 0x03],
        [0, 0, 0, 0],
        [0, 0, 0, 0],
        [0xff, 0xff, 0xff, 0x03],
    ] {
        varint(&mut body, 4);
        body.extend_from_slice(&mask);
    }
    varint(&mut body, 26);
    for i in 0..26u8 {
        varint(&mut body, 2048);
        body.extend(std::iter::repeat_n(i.wrapping_mul(17), 2048));
    }
    varint(&mut body, 0);
    let id = loam_protocol::generated::play::clientbound::LevelChunkWithLight::ID;
    let packet = play::Clientbound::decode(id, &body).unwrap();
    (packet, body)
}

fn codecs(c: &mut Criterion) {
    let packets = largest();
    let mut group = c.benchmark_group("play_clientbound");
    for (packet, body) in &packets {
        let id = format!("{} ({} bytes)", packet.name(), body.len());
        group.throughput(Throughput::Bytes(u64::try_from(body.len()).unwrap()));
        group.bench_with_input(BenchmarkId::new("encode", &id), packet, |b, p| {
            b.iter(|| {
                let mut out = Vec::with_capacity(body.len());
                p.encode_body(&mut out);
                out
            });
        });
        group.bench_with_input(BenchmarkId::new("decode", &id), body, |b, body| {
            b.iter(|| play::Clientbound::decode(packet.id(), body).unwrap());
        });
    }
    group.finish();
}

criterion_group!(benches, codecs);
criterion_main!(benches);
