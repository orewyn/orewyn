//! Framing with compression, on a payload shaped like chunk data: long runs
//! of repeated bytes with some noise.

#![allow(missing_docs, clippy::unwrap_used, reason = "benchmark harness")]

use bytes::BytesMut;
use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use loam_net::frame;

const THRESHOLD: Option<usize> = Some(256);

/// `len` bytes: runs of one value, with a pseudo-random byte every 16.
fn payload(len: usize) -> Vec<u8> {
    let mut state: u32 = 0x1234_5678;
    (0..len)
        .map(|i| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if i % 16 == 0 {
                state.to_be_bytes()[0]
            } else {
                u8::try_from(i / 256 % 8).unwrap()
            }
        })
        .collect()
}

fn compression(c: &mut Criterion) {
    let mut group = c.benchmark_group("frame");
    for len in [1_024, 16_384, 262_144] {
        let data = payload(len);
        let framed = frame::encode(&data, THRESHOLD);
        group.throughput(Throughput::Bytes(u64::try_from(len).unwrap()));
        group.bench_with_input(BenchmarkId::new("compress", len), &data, |b, d| {
            b.iter(|| frame::encode(d, THRESHOLD));
        });
        group.bench_with_input(BenchmarkId::new("decompress", len), &framed, |b, f| {
            b.iter(|| {
                let mut buf = BytesMut::from(f.as_slice());
                frame::decode(&mut buf, THRESHOLD).unwrap()
            });
        });
    }
    group.finish();
}

criterion_group!(benches, compression);
criterion_main!(benches);
