//! Light after block changes: the queues against lighting every chunk again, on a closed world
//! of 3 by 3 chunks.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::provider::Lighting;
use orewyn_shared::world::{Chunk, SectionLight};
use proptest::prelude::*;

use crate::vanilla::light::common::*;

/// A stone floor at the bottom, so that no chunk section is all air: there vanilla forgets a
/// shape that closes a column, and only a new lighting of the chunk would notice.
fn world(f: impl Fn(i32, i32, i32) -> Option<u32>) -> Vec<Chunk> {
    let mut chunks = Vec::new();
    for z in -1..=1 {
        for x in -1..=1 {
            chunks.push(chunk_with(x, z, |bx, y, bz| {
                f(bx, y, bz).or_else(|| (y == -16).then_some(STONE))
            }));
        }
    }
    relight(&mut chunks);
    chunks
}

/// Lights every chunk of the world from the others.
fn relight(chunks: &mut [Chunk]) {
    let lighting = lighting();
    let lights: Vec<_> = chunks
        .iter()
        .map(|c| {
            let around: Vec<(i8, i8, &Chunk)> = chunks
                .iter()
                .filter(|n| n.pos != c.pos)
                .filter_map(|n| {
                    let dx = i8::try_from(n.pos.x - c.pos.x).ok()?;
                    let dz = i8::try_from(n.pos.z - c.pos.z).ok()?;
                    (dx.abs() <= 1 && dz.abs() <= 1).then_some((dx, dz, n))
                })
                .collect();
            lighting.light_chunk(c, &neighbours(&around)).unwrap()
        })
        .collect();
    for (chunk, light) in chunks.iter_mut().zip(lights) {
        chunk.light = light;
    }
}

/// Places the blocks, updates the light and applies what differs.
fn edit(chunks: &mut [Chunk], edits: &[(Pos, u32)]) {
    for &([x, y, z], state) in edits {
        let pos = orewyn_shared::world::ChunkPos::of_block(x, z);
        let chunk = chunks.iter_mut().find(|c| c.pos == pos).unwrap();
        chunk.set_block(x, y, z, state).unwrap();
    }
    let changed: Vec<Pos> = edits.iter().map(|(pos, _)| *pos).collect();
    let sections = {
        let refs: Vec<&Chunk> = chunks.iter().collect();
        lighting().update(&refs, &changed)
    };
    for s in sections {
        let chunk = chunks.iter_mut().find(|c| c.pos == s.chunk).unwrap();
        let layer = if s.sky {
            &mut chunk.light.sky
        } else {
            &mut chunk.light.block
        };
        layer[s.index] = s.light;
    }
}

fn levels(layer: &[SectionLight]) -> Vec<Option<u8>> {
    let cells = |s: &SectionLight| {
        (0..4096)
            .map(|i| s.get(i & 15, i >> 8, (i >> 4) & 15))
            .collect::<Vec<_>>()
    };
    layer.iter().flat_map(cells).collect()
}

fn assert_as_relit(chunks: &[Chunk]) {
    let mut fresh = chunks.to_vec();
    relight(&mut fresh);
    for (got, want) in chunks.iter().zip(&fresh) {
        assert!(
            levels(&got.light.sky) == levels(&want.light.sky),
            "sky {:?}",
            got.pos
        );
        assert!(
            levels(&got.light.block) == levels(&want.light.block),
            "block {:?}",
            got.pos
        );
    }
}

#[test]
fn a_torch_that_is_placed_and_removed_leaves_no_light() {
    let mut chunks = world(|_, _, _| None);
    edit(&mut chunks, &[([0, 0, 0], TORCH)]);
    assert_as_relit(&chunks);
    edit(&mut chunks, &[([0, 0, 0], AIR)]);
    assert_as_relit(&chunks);
}

#[test]
fn a_roof_darkens_the_column_and_a_hole_opens_it_again() {
    let mut chunks = world(|_, y, _| (y == 8).then_some(STONE));
    edit(&mut chunks, &[([3, 8, 3], AIR)]);
    assert_as_relit(&chunks);
    edit(&mut chunks, &[([3, 8, 3], SLAB)]);
    assert_as_relit(&chunks);
    edit(&mut chunks, &[([3, 8, 3], STONE), ([4, 8, 3], GLASS)]);
    assert_as_relit(&chunks);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn random_changes_give_the_light_of_a_new_lighting(
        batches in proptest::collection::vec(
            proptest::collection::vec(
                ((-6i32..22, -15i32..16, -6i32..22), 0u32..8),
                1..24,
            ),
            1..6,
        ),
    ) {
        let mut chunks = world(|x, y, z| (y < 0 && (x + y * 3 + z * 5) % 4 != 0).then_some(STONE));
        for batch in batches {
            let edits: Vec<(Pos, u32)> = batch
                .into_iter()
                .map(|((x, y, z), s)| ([x, y, z], s))
                .collect();
            edit(&mut chunks, &edits);
            assert_as_relit(&chunks);
        }
    }
}
