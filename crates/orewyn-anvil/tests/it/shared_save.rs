//! A save of chunks that a running world shares writes what the world holds beside them.
#![allow(missing_docs, reason = "a test file")]

use std::sync::Arc;

use crate::helpers::{VERSION, codec, overworld, stone_chunk};
use orewyn_anvil::AnvilStorage;
use orewyn_model::model::saving::{Held, Saving};
use orewyn_model::model::world_storage::WorldStorage;
use orewyn_shared::world::ticks::{ChunkTicks, SavedTick, TickPriority};
use orewyn_shared::world::{BlockPos, ChunkPos};

#[test]
fn what_the_world_holds_is_saved_without_changing_the_shared_chunk() {
    let dir = tempfile::tempdir().unwrap();
    let storage = AnvilStorage::new(codec(VERSION));
    let path = dir.path().to_str().unwrap();
    storage.open("orewyn:world", path, &overworld()).unwrap();
    let chunk = Arc::new(stone_chunk(&codec(VERSION), 0, 0));
    let tick = SavedTick {
        pos: BlockPos { x: 1, y: -64, z: 2 },
        name: "minecraft:stone".into(),
        delay: 3,
        priority: TickPriority::from_value(0),
    };
    let saving = Saving {
        chunk: Arc::clone(&chunk),
        held: Held {
            ticks: Some(ChunkTicks {
                blocks: vec![tick.clone()],
                fluids: Vec::new(),
            }),
            inhabited_time: Some(42),
            ..Held::default()
        },
    };
    storage.save_shared("orewyn:world", &[saving]).unwrap();
    assert!(chunk.ticks.blocks.is_empty());
    let loaded = storage
        .load("orewyn:world", &[ChunkPos { x: 0, z: 0 }])
        .unwrap();
    let loaded = loaded[0].as_ref().unwrap();
    assert_eq!(loaded.ticks.blocks, [tick]);
    assert_eq!(loaded.inhabited_time(), 42);
}
