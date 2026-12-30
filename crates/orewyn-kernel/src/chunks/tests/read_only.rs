//! Worlds that are not written: read-only ones, and those that a backup copies.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use orewyn_shared::world::ChunkPos;

use super::mock::{Memory, Test};
use super::writes::{Spill, square, whole};
use super::{Providers, origin, providers, run, settings, world};
use crate::kernel::tick::pool::Pool;

const AT: [i32; 3] = [1, -40, 1];

pub const REPORT: &str = r#"{
  "minecraft:air": {"states": [{"id": 0, "default": true}]},
  "minecraft:stone": {"states": [{"id": 1, "default": true}]}
}"#;

#[test]
fn a_read_only_world_saves_nothing_and_keeps_only_changed_chunks() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut s = settings();
    s.read_only = true;
    s.save_interval = 1;
    s.blocks = orewyn_shared::world::BlockRegistry::from_report(REPORT)
        .ok()
        .map(Arc::new);
    let mut w = world(providers(&generator, &mem), s);
    let pool = Pool::single();
    run(&mut w, &pool, &origin(), 12);
    assert!(w.set_block(AT, 1).is_some());
    // A block entity changes in another chunk, with no block change.
    w.set_block_entity([17, -40, 1], vec![1]);

    let far = [ChunkPos { x: 100, z: 100 }];
    run(&mut w, &pool, &far, 12);
    w.flush(&pool);

    assert_eq!(mem.saves.load(Ordering::Relaxed), 0);
    let kept = w.get(ChunkPos { x: 0, z: 0 });
    assert_eq!(kept.and_then(|c| c.block(AT[0], AT[1], AT[2])), Some(1));
    assert!(w.block_entity([17, -40, 1]).is_some());
    assert!(
        w.get(ChunkPos { x: -1, z: -1 }).is_none(),
        "an unchanged chunk unloads"
    );
}

#[test]
fn a_backed_up_world_is_written_only_after_the_copy() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut w = world(providers(&generator, &mem), settings());
    let pool = Pool::single();
    run(&mut w, &pool, &origin(), 12);
    w.backing_up = true;
    w.flush(&pool);
    assert_eq!(mem.saves.load(Ordering::Relaxed), 0);
    assert!(w.unsaved() > 0, "the chunks wait in memory");

    w.backing_up = false;
    w.flush(&pool);
    assert_eq!(w.unsaved(), 0);
}

#[test]
fn with_no_storage_a_chunk_that_neighbours_wrote_into_stays() {
    let generator = Arc::new(Spill::default());
    let providers = Providers {
        generator: Some(Arc::<Spill>::clone(&generator)),
        ..Providers::default()
    };
    let mut w = world(providers, settings());
    let pool = Pool::single();
    run(&mut w, &pool, &origin(), 80);
    run(&mut w, &pool, &[ChunkPos { x: 3, z: 0 }], 80);
    run(&mut w, &pool, &origin(), 80);
    for pos in square(1) {
        whole(&w, pos);
    }
}
