//! Stored chunks that are loaded beside the ticks.

use orewyn_model::clock::{Clock as _, SystemClock, sleep_blocking};
use std::sync::Arc;
use std::time::Duration;

use orewyn_shared::world::behaviour::Flags;
use orewyn_shared::world::{ChunkPos, Status};

use super::mock::{Memory, Test};
use super::{origin, providers, settings, world};
use crate::kernel::chunks::{Settings, WorldChunks, Write};
use crate::kernel::replay::ChunkJobs;
use crate::kernel::tick::pool::Pool;

const HOME: ChunkPos = ChunkPos { x: 0, z: 0 };

fn saved_world(mem: &Arc<Memory>) -> WorldChunks {
    let generator = Arc::new(Test { calls: 0.into() });
    let s = Settings {
        beside_ticks: true,
        ..settings()
    };
    world(providers(&generator, mem), s)
}

/// A storage that holds the chunks around the origin.
fn stored() -> Arc<Memory> {
    let mem = Arc::new(Memory::default());
    let mut w = saved_world(&mem);
    let pool = Pool::single();
    until(&mut w, &pool, |w| {
        w.full(HOME).is_some() && w.behind.is_empty()
    });
    w.flush(&pool);
    mem
}

/// Ticks at the origin until `done`, and returns what each tick did.
fn until(w: &mut WorldChunks, pool: &Pool, done: impl Fn(&WorldChunks) -> bool) -> Vec<ChunkJobs> {
    let started = SystemClock.now();
    let mut ticks = Vec::new();
    while !done(w) {
        assert!(
            SystemClock.since(started) < Duration::from_secs(30),
            "the chunks did not come"
        );
        w.tick(pool, &origin());
        ticks.push(w.flights.log.clone());
        sleep_blocking(Duration::from_millis(1));
    }
    ticks
}

#[test]
fn a_tick_does_not_wait_for_a_load() {
    let pool = Pool::single();
    let mem = stored();
    let mut w = saved_world(&mem);
    let gate = mem.reads.lock().unwrap();
    for _ in 0..3 {
        assert!(w.tick(&pool, &origin()).ready.is_empty());
    }
    assert!(w.get(HOME).is_none());
    drop(gate);
    until(&mut w, &pool, |w| w.full(HOME).is_some());
}

#[test]
fn a_replay_applies_each_load_in_the_tick_of_the_recording() {
    let pool = Pool::single();
    let mem = stored();
    let mut recorded = saved_world(&mem);
    let ticks = until(&mut recorded, &pool, |w| {
        w.full(HOME).is_some() && w.behind.is_empty()
    });
    assert!(ticks.iter().any(|t| !t.loaded.is_empty()));

    let mut replayed = saved_world(&mem);
    for jobs in &ticks {
        replayed.replay_jobs(jobs.clone());
        replayed.tick(&pool, &origin());
        assert_eq!(replayed.flights.log.loaded, jobs.loaded);
    }
    assert_eq!(replayed.full(HOME), recorded.full(HOME));
}

#[test]
fn a_write_to_a_chunk_that_is_being_loaded_waits_for_it() {
    let pool = Pool::single();
    let mem = stored();
    let mut w = saved_world(&mem);
    let gate = mem.reads.lock().unwrap();
    w.load_stored(&[HOME]);
    w.tick(&pool, &[]);
    let write = Write::Block([1, -60, 1], 5, Flags::QUIET);
    assert!(w.hold(write).is_none(), "the chunk is not there yet");
    assert!(w.take_held().is_empty());
    drop(gate);
    let started = SystemClock.now();
    while w.get(HOME).is_none() {
        assert!(
            SystemClock.since(started) < Duration::from_secs(30),
            "no chunk"
        );
        w.tick(&pool, &[]);
    }
    assert!(w.get(HOME).is_some_and(|c| c.status == Status::Full));
    assert_eq!(w.take_held().len(), 1);
}

#[test]
fn a_save_that_cannot_wait_loads_what_writes_wait_for() {
    let pool = Pool::single();
    let mem = stored();
    let mut w = saved_world(&mem);
    w.load_stored(&[HOME]);
    let write = Write::Block([1, -60, 1], 5, Flags::QUIET);
    w.tick(&pool, &[]);
    let _ = w.hold(write);
    w.load_held(&pool);
    assert!(w.get(HOME).is_some());
}
