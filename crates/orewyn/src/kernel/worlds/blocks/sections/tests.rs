use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos, Dimension, Formats, Strategy};

use crate::kernel::{SharedHandles, WorldLimits, Worlds};

const AT: [i32; 3] = [0, 0, 0];

fn chunk(state: u32) -> Arc<Chunk> {
    let formats = Formats {
        blocks: Strategy::Blocks { global_bits: 15 },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    let pos = ChunkPos { x: 0, z: 0 };
    let mut chunk = Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0);
    let _ = chunk.set_block(1, 2, 3, state);
    Arc::new(chunk)
}

fn version(answer: &[u8]) -> u64 {
    u64::from_le_bytes(*answer.first_chunk().unwrap())
}

#[test]
fn a_section_is_answered_again_only_when_it_changed() {
    let worlds = Worlds::new(
        SharedHandles::new(),
        "w".to_owned(),
        WorldLimits {
            max_worlds: 1,
            bus_payload: 0,
            bus_per_tick: 0,
            entities: 0,
        },
    );
    assert_eq!(worlds.section_at("w", AT, 0), 0u64.to_le_bytes());

    worlds.publish_chunks("w", [chunk(5)], &[]);
    let first = worlds.section_at("w", AT, 0);
    let (states, rest) = first[8..].as_chunks::<4>();
    assert!(rest.is_empty());
    assert_eq!(states.len(), 4096);
    assert_eq!(u32::from_le_bytes(states[2 * 256 + 3 * 16 + 1]), 5);
    assert!(worlds.section_at("w", AT, version(&first)).is_empty());

    // Another section of the same chunk changes: this one keeps its version.
    let mut above = (*chunk(5)).clone();
    let _ = above.set_block(1, 40, 3, 5);
    worlds.publish_chunks("w", [Arc::new(above)], &[]);
    assert!(worlds.section_at("w", AT, version(&first)).is_empty());

    worlds.publish_chunks("w", [chunk(6)], &[]);
    let second = worlds.section_at("w", AT, version(&first));
    assert!(version(&second) > version(&first));

    // Loaded again with the same blocks: a new version, not one that was given before.
    worlds.publish_chunks("w", [], &[ChunkPos { x: 0, z: 0 }]);
    worlds.publish_chunks("w", [chunk(6)], &[]);
    assert!(version(&worlds.section_at("w", AT, 0)) > version(&second));

    // Above the world.
    assert_eq!(worlds.section_at("w", [0, 100, 0], 0), 0u64.to_le_bytes());
}
