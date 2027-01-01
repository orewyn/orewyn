//! Chunk steps and reads that are taken in between two ticks.

use orewyn_model::clock::{Clock as _, SystemClock, sleep_blocking};
use std::sync::Arc;
use std::time::Duration;

use orewyn_shared::world::ChunkPos;

use super::mock::{Memory, Test};
use super::{origin, providers, settings, world};
use crate::kernel::chunks::{Settings, WorldChunks};
use crate::kernel::replay::ChunkJobs;
use crate::kernel::tick::pool::Pool;

const HOME: ChunkPos = ChunkPos { x: 0, z: 0 };

fn beside() -> WorldChunks {
    let generator = Arc::new(Test { calls: 0.into() });
    let s = Settings {
        beside_ticks: true,
        ..settings()
    };
    world(providers(&generator, &Arc::new(Memory::default())), s)
}

/// One tick, then rounds alone until the chunk at the origin is there. Returns what the tick
/// and each round did.
fn rounds_until_full(w: &mut WorldChunks, pool: &Pool) -> (ChunkJobs, Vec<ChunkJobs>) {
    w.tick(pool, &origin());
    let tick = w.flights.log.clone();
    let started = SystemClock.now();
    let mut rounds = Vec::new();
    while w.full(HOME).is_none() {
        assert!(
            SystemClock.since(started) < Duration::from_secs(30),
            "the chunk did not come without a tick"
        );
        rounds.push(w.advance_between(pool, None));
        sleep_blocking(Duration::from_millis(1));
    }
    (tick, rounds)
}

#[test]
fn a_chain_of_steps_needs_no_further_tick() {
    let pool = Pool::new(2).unwrap();
    let mut w = beside();
    rounds_until_full(&mut w, &pool);
    assert!(
        w.tick(&pool, &origin()).ready.contains(&HOME),
        "the next tick reports what the rounds made"
    );
}

#[test]
fn a_replay_does_in_each_round_what_the_recording_did() {
    let mut recorded = beside();
    let (tick, rounds) = rounds_until_full(&mut recorded, &Pool::new(2).unwrap());

    let pool = Pool::single();
    let mut replayed = beside();
    replayed.replay_jobs(tick.clone());
    replayed.tick(&pool, &origin());
    assert_eq!(replayed.flights.log, tick);
    for round in rounds {
        assert_eq!(replayed.advance_between(&pool, Some(round.clone())), round);
    }
    assert_eq!(replayed.full(HOME), recorded.full(HOME));
}
