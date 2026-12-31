//! Chunks that a writing step touched, in worlds that no storage takes them from
//! ([ADR-3367](../../../../../docs/adr/ADR-3367-decorated-chunks-are-held-packed-when-they-leave.md)).

use orewyn_model::clock::{Clock as _, SystemClock, sleep_blocking};
use std::sync::Arc;
use std::time::Duration;

use orewyn_shared::world::{ChunkPos, Dimension, DimensionType, Status};

use super::mock::{Dark, Memory};
use super::writes::{Spill, square, whole};
use super::{Providers, origin, settings, world};
use crate::kernel::chunks::{Settings, Template, WorldChunks};
use crate::kernel::tick::pool::Pool;
use crate::model::world_storage::WorldStorage;

const TICKS: usize = 80;
const AWAY: [ChunkPos; 1] = [ChunkPos { x: 3, z: 0 }];
const HOME: ChunkPos = ChunkPos { x: 0, z: 0 };

fn spill(storage: bool, s: Settings) -> WorldChunks {
    let providers = Providers {
        generator: Some(Arc::new(Spill::default())),
        storage: storage.then(|| -> Arc<dyn WorldStorage> { Arc::new(Memory::default()) }),
        lighting: Some(Arc::new(Dark)),
        ..Providers::default()
    };
    world(providers, s)
}

fn read_only() -> Settings {
    Settings {
        read_only: true,
        ..settings()
    }
}

/// As the kernel ticks a world: a chunk near one that waits to be lit again stays until it is.
fn live(w: &mut WorldChunks, pool: &Pool, at: &[ChunkPos]) {
    for _ in 0..TICKS {
        w.tick(pool, at);
        w.relight(pool, true);
    }
}

/// Runs at home, away from it and at home again, and checks that no chunk lost what its
/// neighbours wrote into it.
fn there_and_back(w: &mut WorldChunks) {
    let pool = Pool::single();
    live(w, &pool, &origin());
    live(w, &pool, &AWAY);
    let gone = ChunkPos { x: -1, z: 0 };
    assert!(w.get(gone).is_none(), "a decorated chunk leaves");
    live(w, &pool, &origin());
    for pos in square(1) {
        whole(w, pos);
    }
}

#[test]
fn a_chunk_of_a_read_only_world_comes_back_with_what_its_neighbours_wrote() {
    there_and_back(&mut spill(true, read_only()));
}

#[test]
fn a_chunk_of_a_world_without_storage_comes_back_with_what_its_neighbours_wrote() {
    there_and_back(&mut spill(false, settings()));
}

#[test]
fn a_chunk_of_a_copy_comes_back_with_what_its_neighbours_wrote() {
    let dimension = DimensionType {
        id: "minecraft:overworld".to_owned(),
        extent: Dimension {
            min_y: -64,
            height: 32,
            sky_light: true,
        },
        logical_height: 32,
        has_ceiling: false,
        ambient_light: 0.0,
    };
    let empty = Arc::new(Memory::default());
    let template = Template::open("empty", empty, "templates/empty", &dimension, 10).unwrap();
    there_and_back(&mut spill(false, settings()).copy_of(Arc::new(template)));
}

#[test]
fn a_chunk_that_left_before_it_was_full_is_finished_when_it_comes_back() {
    let mut w = spill(false, settings());
    let pool = Pool::single();
    // Two ticks decorate the ring around the view, which never reaches `full`.
    live(&mut w, &pool, &origin());
    let ring = ChunkPos { x: -2, z: 0 };
    assert!(w.get(ring).is_some_and(|c| c.status < Status::Full));
    live(&mut w, &pool, &[ChunkPos { x: 30, z: 0 }]);
    assert!(w.get(ring).is_none());
    live(&mut w, &pool, &[ChunkPos { x: -2, z: 0 }]);
    whole(&w, ring);
}

#[test]
fn what_reads_the_chunks_that_are_not_loaded_reads_the_held_ones() {
    let mut w = spill(true, read_only());
    let pool = Pool::single();
    live(&mut w, &pool, &origin());
    let was = w.full(HOME).unwrap();
    live(&mut w, &pool, &[ChunkPos { x: 30, z: 0 }]);
    assert!(w.get(HOME).is_none());
    assert_eq!(
        w.read_stored(&pool, &[HOME]).unwrap(),
        [Some(Arc::clone(&was))]
    );
    let export = w.export_source(None).unwrap();
    assert!(export.chunks("").unwrap().contains(&HOME));
    let read = export.load("", &[HOME]).unwrap();
    assert_eq!(read, [Some((*was).clone())]);
    assert!(w.snapshot().unwrap().contains(&was));
    w.reset();
    assert_eq!(w.read_stored(&pool, &[HOME]).unwrap(), [None]);
}

/// Ticks at `at` until `done`, beside the ticks, and returns what each tick did.
fn until(
    w: &mut WorldChunks,
    at: ChunkPos,
    done: impl Fn(&WorldChunks) -> bool,
) -> Vec<(ChunkPos, crate::kernel::replay::ChunkJobs)> {
    let pool = Pool::single();
    let started = SystemClock.now();
    let mut ticks = Vec::new();
    while !done(w) {
        assert!(
            SystemClock.since(started) < Duration::from_secs(30),
            "the chunks did not come"
        );
        w.tick(&pool, &[at]);
        w.relight(&pool, true);
        ticks.push((at, w.flights.log.clone()));
        sleep_blocking(Duration::from_millis(1));
    }
    ticks
}

#[test]
fn a_replay_takes_in_each_packed_chunk_in_the_tick_of_the_recording() {
    let beside = || {
        let s = Settings {
            beside_ticks: true,
            ..settings()
        };
        spill(false, s)
    };
    let home = |w: &WorldChunks| square(1).iter().all(|p| w.full(*p).is_some());
    let mut recorded = beside();
    let mut ticks = until(&mut recorded, HOME, |w| home(w) && w.behind.is_empty());
    let gone = |w: &WorldChunks| square(1).iter().all(|p| w.get(*p).is_none());
    ticks.extend(until(&mut recorded, ChunkPos { x: 30, z: 0 }, gone));
    ticks.extend(until(&mut recorded, HOME, home));
    assert!(ticks.iter().any(|(_, t)| !t.packed.is_empty()));
    for pos in square(1) {
        whole(&recorded, pos);
    }

    let mut replayed = beside();
    let pool = Pool::single();
    for (at, jobs) in &ticks {
        replayed.replay_jobs(jobs.clone());
        replayed.tick(&pool, &[*at]);
        replayed.relight(&pool, true);
        assert_eq!(replayed.flights.log.packed, jobs.packed);
        assert_eq!(replayed.flights.log.loaded, jobs.loaded);
    }
    for pos in square(1) {
        assert_eq!(replayed.full(pos), recorded.full(pos));
    }
}
