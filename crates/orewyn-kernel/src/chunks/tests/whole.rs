//! A world whose storage keeps it in one file: the tick hands the chunks over and never waits
//! for the file, which is written once for each save interval.

use orewyn_model::clock::{Clock as _, SystemClock, sleep_blocking};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use orewyn_shared::world::ChunkPos;

use super::mock::{Memory, Test};
use super::{origin, providers, run, settings, world};
use crate::kernel::chunks::{Settings, WorldChunks};
use crate::kernel::tick::pool::Pool;

const AT: [i32; 3] = [1, -40, 1];
const FAR: [ChunkPos; 1] = [ChunkPos { x: 100, z: 100 }];

fn whole_world(save_interval: u64) -> (Arc<Memory>, WorldChunks) {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    mem.whole.store(true, Ordering::Relaxed);
    let s = Settings {
        beside_ticks: true,
        save_interval,
        ..settings()
    };
    let mut w = world(providers(&generator, &mem), s);
    let (pool, started) = (Pool::single(), SystemClock.now());
    while w.full(origin()[0]).is_none() || !w.behind.is_empty() {
        assert!(
            SystemClock.since(started) < Duration::from_secs(30),
            "no chunks"
        );
        w.tick(&pool, &origin());
        sleep_blocking(Duration::from_millis(1));
    }
    (mem, w)
}

fn commits(mem: &Memory) -> usize {
    mem.commits.load(Ordering::Relaxed)
}

#[test]
fn a_tick_hands_the_chunks_over_while_the_file_is_written() {
    let (mem, mut w) = whole_world(1);
    let gate = mem.gate.lock().unwrap();
    let written = commits(&mem);
    w.set_block_entity(AT, vec![1]);
    run(&mut w, &Pool::single(), &origin(), 5);
    assert_eq!(w.unsaved(), 0, "storage has the chunk");
    assert_eq!(commits(&mem), written, "the file is still being written");
    drop(gate);
    w.flush(&Pool::single());
    assert!(commits(&mem) > written);
}

#[test]
fn a_leaving_chunk_waits_for_the_interval_to_be_written() {
    let (mem, mut w) = whole_world(0);
    w.set_block_entity(AT, vec![1]);
    run(&mut w, &Pool::single(), &FAR, 20);
    assert!(w.get(origin()[0]).is_none(), "storage keeps it, so it left");
    assert_eq!(commits(&mem), 0);
    assert!(mem.chunks.lock().unwrap().contains_key(&origin()[0]));
    w.flush(&Pool::single());
    assert_eq!(commits(&mem), 1);
}

#[test]
fn a_file_that_was_not_written_counts_as_unsaved() {
    let (mem, mut w) = whole_world(0);
    mem.fail_saves.store(1, Ordering::Relaxed);
    w.flush(&Pool::single());
    assert_eq!(w.unsaved(), 1);
    assert_eq!(w.take_save_failures(), 1);
    w.flush(&Pool::single());
    assert_eq!(w.unsaved(), 0);
    assert_eq!(commits(&mem), 1);
}
