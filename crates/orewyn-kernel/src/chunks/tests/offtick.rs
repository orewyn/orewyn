//! Chunks that are saved beside the ticks.

use orewyn_model::clock::{Clock as _, SystemClock, sleep_blocking};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use orewyn_shared::world::{BlockPos, ChunkPos};

use super::mock::{Memory, Test};
use super::{origin, providers, run, settings, world};
use crate::kernel::chunks::{Settings, WorldChunks};
use crate::kernel::replay::ChunkJobs;
use crate::kernel::tick::pool::Pool;

const HOME: ChunkPos = ChunkPos { x: 0, z: 0 };
const AT: [i32; 3] = [1, -40, 1];
const FAR: [ChunkPos; 1] = [ChunkPos { x: 100, z: 100 }];

fn saving() -> Settings {
    Settings {
        beside_ticks: true,
        max_chained_neighbor_updates: 1_000_000,
        save_interval: 1,
        ..settings()
    }
}

fn saved_world() -> (Arc<Memory>, WorldChunks) {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let w = world(providers(&generator, &mem), saving());
    (mem, w)
}

/// Ticks at `at` until `done`, and returns what each tick handed out and took back.
fn until(
    w: &mut WorldChunks,
    at: &[ChunkPos],
    done: impl Fn(&WorldChunks) -> bool,
) -> Vec<ChunkJobs> {
    let (pool, started) = (Pool::single(), SystemClock.now());
    let mut ticks = Vec::new();
    while !done(w) {
        assert!(
            SystemClock.since(started) < Duration::from_secs(30),
            "the chunks did not come"
        );
        w.tick(&pool, at);
        ticks.push(w.flights.log.clone());
        sleep_blocking(Duration::from_millis(1));
    }
    ticks
}

fn made(w: &WorldChunks) -> bool {
    w.full(HOME).is_some() && w.behind.is_empty()
}

fn stored_in(mem: &Memory) -> Option<Vec<u8>> {
    let chunks = mem.chunks.lock().unwrap();
    let at = BlockPos {
        x: AT[0],
        y: AT[1],
        z: AT[2],
    };
    Some(chunks.get(&HOME)?.block_entities.get(&at)?.nbt.clone())
}

#[test]
fn a_tick_does_not_wait_for_a_save() {
    let (mem, mut w) = saved_world();
    let gate = mem.gate.lock().unwrap();
    until(&mut w, &origin(), made);
    assert_eq!(mem.saves.load(Ordering::Relaxed), 0);
    assert!(w.unsaved() > 0, "the writes are under way");
    drop(gate);
    until(&mut w, &origin(), |w| w.unsaved() == 0);
}

#[test]
fn a_chunk_leaves_only_after_its_write_is_confirmed() {
    let (mem, mut w) = saved_world();
    until(&mut w, &origin(), |w| made(w) && w.unsaved() == 0);
    let gate = mem.gate.lock().unwrap();
    w.set_block_entity(AT, vec![1]);
    for _ in 0..20 {
        w.tick(&Pool::single(), &FAR);
    }
    assert!(w.get(HOME).is_some(), "its write is not confirmed");
    // Changed after the snapshot was taken: what storage gets last is this.
    w.set_block_entity(AT, vec![2]);
    drop(gate);
    until(&mut w, &FAR, |w| w.get(HOME).is_none());
    assert_eq!(stored_in(&mem), Some(vec![2]));
}

#[test]
fn a_change_during_a_write_is_written_after_it() {
    let (mem, mut w) = saved_world();
    until(&mut w, &origin(), |w| made(w) && w.unsaved() == 0);
    let gate = mem.gate.lock().unwrap();
    w.set_block_entity(AT, vec![1]);
    w.tick(&Pool::single(), &origin());
    w.set_block_entity(AT, vec![2]);
    drop(gate);
    w.flush(&Pool::single());
    assert_eq!(w.unsaved(), 0, "flush waits for every write");
    assert_eq!(stored_in(&mem), Some(vec![2]));
}

#[test]
fn a_failed_write_is_tried_again() {
    let (mem, mut w) = saved_world();
    mem.fail_saves.store(2, Ordering::Relaxed);
    until(&mut w, &origin(), |w| made(w) && w.unsaved() == 0);
    assert_eq!(w.take_save_failures(), 2);
    assert!(mem.chunks.lock().unwrap().contains_key(&HOME));
}

#[test]
fn a_replay_takes_back_the_writes_that_the_recording_counted() {
    let (_, mut recorded) = saved_world();
    let ticks = until(&mut recorded, &origin(), |w| made(w) && w.unsaved() == 0);
    assert!(ticks.iter().any(|t| t.written > 0));

    let (_, mut replayed) = saved_world();
    let pool = Pool::single();
    for jobs in &ticks {
        replayed.replay_jobs(jobs.clone());
        replayed.tick(&pool, &origin());
        assert_eq!(replayed.flights.log.written, jobs.written);
    }
    assert_eq!(replayed.unsaved(), 0);
}

#[test]
fn a_snapshot_takes_what_is_under_way_and_nothing_later() {
    let (mem, mut w) = saved_world();
    until(&mut w, &origin(), |w| made(w) && w.unsaved() == 0);
    let gate = mem.gate.lock().unwrap();
    w.set_block_entity(AT, vec![1]);
    // The periodic save hands the writer the first change.
    w.tick(&Pool::single(), &origin());
    w.set_block_entity(AT, vec![2]);
    let mark = w.snapshot_save(&Pool::single());
    w.backing_up = true;
    w.set_block_entity(AT, vec![3]);
    assert!(!w.has_written(&mark));
    drop(gate);
    until(&mut w, &origin(), |w| w.has_written(&mark));
    assert_eq!(w.missing(&mark), 0);
    assert_eq!(stored_in(&mem), Some(vec![2]));
}

/// A batch that crossed the edge of a region would have storage sync its files again.
#[test]
fn the_batches_of_a_save_end_at_the_edge_of_a_region() {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let mut w = world(providers(&generator, &mem), settings());
    run(&mut w, &Pool::single(), &origin(), 12);
    let regions: Vec<BTreeSet<(i32, i32)>> = w
        .batches(None, false)
        .iter()
        .map(|batch| {
            let of_chunk = |(pos, _): &(ChunkPos, u64)| (pos.x >> 5, pos.z >> 5);
            batch.versions.iter().map(of_chunk).collect()
        })
        .collect();
    assert!(regions.len() >= 4, "{regions:?}");
    assert!(
        regions.iter().all(|in_batch| in_batch.len() == 1),
        "{regions:?}"
    );
}
