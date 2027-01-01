//! Benchmark of the chunk model: a read and a write of one block, and the chunk packet, on a
//! chunk with ground in eight sections. Run with `cargo bench -p orewyn --bench chunk`.

#![allow(missing_docs, clippy::unwrap_used, reason = "benchmark harness")]

use std::hint::black_box;

use criterion::{Criterion, criterion_group, criterion_main};
use orewyn_shared::world::{
    Chunk, ChunkPos, Dimension, Formats, HeightmapKind, SectionLight, Status, Strategy,
};

fn ground() -> Chunk {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    let pos = ChunkPos { x: 0, z: 0 };
    let mut chunk = Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0);
    chunk.status = Status::Full;
    for i in 0..(16 * 16 * 128) {
        chunk.set_block(i % 16, -64 + i / 256, i / 16 % 16, (i % 12).cast_unsigned());
    }
    for kind in HeightmapKind::ALL {
        chunk.heightmaps.set_map(kind, [128; 256]);
    }
    chunk.light.make_mut().sky.fill(SectionLight::Uniform(15));
    chunk.light.make_mut().block.fill(SectionLight::Uniform(0));
    chunk.pack();
    chunk
}

fn benches(c: &mut Criterion) {
    let mut chunk = ground();
    c.bench_function("chunk/block", |b| {
        b.iter(|| chunk.block(black_box(5), black_box(-30), black_box(9)));
    });
    let mut state = 0;
    c.bench_function("chunk/set_block", |b| {
        b.iter(|| {
            state = (state + 1) % 12;
            chunk.set_block(black_box(5), -30, 9, black_box(state))
        });
    });
    c.bench_function("chunk/packet", |b| {
        b.iter(|| orewyn::edge::chunk_payload(black_box(&chunk), None).unwrap());
    });
}

criterion_group!(chunk, benches);
criterion_main!(chunk);
