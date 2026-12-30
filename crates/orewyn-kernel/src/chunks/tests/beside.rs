//! Chunks that are made beside the ticks.

use orewyn_model::clock::{Clock as _, SystemClock, sleep_blocking};
use std::collections::BTreeMap;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{Chunk, ChunkPos, Status, StatusPlan};

use super::mock::{Memory, Test};
use super::{origin, providers, settings, world};
use crate::kernel::chunks::{Settings, WorldChunks};
use crate::kernel::tick::pool::Pool;

const HOME: ChunkPos = ChunkPos { x: 0, z: 0 };
/// How long a test waits for the threads before it gives up.
const PATIENCE: Duration = Duration::from_secs(30);

fn beside() -> Settings {
    Settings {
        beside_ticks: true,
        max_chained_neighbor_updates: 1_000_000,
        ..settings()
    }
}

/// Ticks at `at` until `done`.
fn until(w: &mut WorldChunks, pool: &Pool, at: &[ChunkPos], done: impl Fn(&WorldChunks) -> bool) {
    let started = SystemClock.now();
    while !done(w) {
        assert!(
            SystemClock.since(started) < PATIENCE,
            "the chunks did not come"
        );
        w.tick(pool, at);
        sleep_blocking(Duration::from_millis(1));
    }
}

/// Ticks at the origin until the generator is called, which the load of a chunk comes before.
fn until_called(w: &mut WorldChunks, pool: &Pool, calls: &Receiver<ChunkPos>) -> ChunkPos {
    let started = SystemClock.now();
    loop {
        w.tick(pool, &origin());
        if let Ok(pos) = calls.recv_timeout(Duration::from_millis(1)) {
            return pos;
        }
        assert!(
            SystemClock.since(started) < PATIENCE,
            "the generator was not called"
        );
    }
}

fn settled(w: &WorldChunks) -> bool {
    !w.entries.is_empty() && w.behind.is_empty()
}

fn chunks(w: &WorldChunks) -> BTreeMap<ChunkPos, Option<Chunk>> {
    let chunk = |e: &super::super::entry::Entry| e.chunk.as_ref().map(|c| (**c).clone());
    w.entries.iter().map(|(p, e)| (*p, chunk(e))).collect()
}

/// Notes the chunk of each call and waits in it until the test lets it go on.
struct Gate {
    called: Mutex<Sender<ChunkPos>>,
    open: Mutex<Receiver<()>>,
    inner: Test,
}

impl Gate {
    fn new() -> (Arc<Self>, Receiver<ChunkPos>, Sender<()>) {
        let (called, calls) = channel();
        let (opener, open) = channel();
        let gate = Self {
            called: Mutex::new(called),
            open: Mutex::new(open),
            inner: Test { calls: 0.into() },
        };
        (Arc::new(gate), calls, opener)
    }

    fn pass(&self, pos: ChunkPos) {
        let _ = self.called.lock().unwrap().send(pos);
        // An error: the test is over and the gate stays open.
        let _ = self.open.lock().unwrap().recv();
    }
}

impl WorldGenerator for Gate {
    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        StatusPlan::single(Status::Features)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        near: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        self.pass(chunk.pos);
        self.inner.generate(ctx, chunk, status, near)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<(i32, i32, i32)> {
        None
    }
}

#[test]
fn ticks_go_on_while_the_generator_is_blocked() {
    let (gate, calls, open) = Gate::new();
    let mut p = providers(&Arc::new(Test { calls: 0.into() }), &Arc::default());
    p.generator = Some(gate);
    let mut w = world(p, beside());
    let pool = Pool::single();
    // The nearest chunk goes first.
    assert_eq!(until_called(&mut w, &pool, &calls), HOME);
    let started = SystemClock.now();
    for _ in 0..200 {
        assert_eq!(w.tick(&pool, &origin()), super::super::Report::default());
    }
    assert!(
        SystemClock.since(started) < Duration::from_secs(5),
        "ticks waited"
    );
    assert!(calls.try_recv().is_err(), "the generator is still blocked");
    drop(open);
    until(&mut w, &pool, &origin(), settled);
    assert!(w.full(HOME).is_some());
}

#[test]
fn chunks_are_the_same_beside_the_ticks_and_in_them() {
    let at = [ChunkPos { x: 3, z: -2 }, ChunkPos { x: -4, z: 1 }];
    let make = |s: Settings, threads| {
        let generator = Arc::new(Test { calls: 0.into() });
        let mut w = world(providers(&generator, &Arc::new(Memory::default())), s);
        let pool = Pool::single().with_beside(threads);
        until(&mut w, &pool, &at, settled);
        chunks(&w)
    };
    let expected = make(settings(), 1);
    assert_eq!(make(beside(), 1), expected);
    assert_eq!(make(beside(), 4), expected);
}

#[test]
fn few_steps_are_out_at_a_time() {
    let (gate, _calls, open) = Gate::new();
    let mut p = providers(&Arc::new(Test { calls: 0.into() }), &Arc::default());
    p.generator = Some(gate);
    let mut w = world(p, beside());
    let pool = Pool::single().with_beside(3);
    // The first steps go out once the chunks are loaded.
    let started = SystemClock.now();
    while w.flights.log.handed_out.is_empty() {
        assert!(SystemClock.since(started) < PATIENCE, "no step went out");
        w.tick(&pool, &origin());
        sleep_blocking(Duration::from_millis(1));
    }
    let mut out = w.flights.log.handed_out.len();
    for _ in 0..5 {
        w.tick(&pool, &origin());
        out += w.flights.log.handed_out.len();
    }
    assert_eq!(out, 6, "two for each thread");
    drop(open);
}

#[test]
fn a_panic_in_the_generator_fails_its_chunk_only() {
    struct Bad(Test);
    impl WorldGenerator for Bad {
        fn plan(&self, _: &WorldCtx) -> StatusPlan {
            StatusPlan::single(Status::Features)
        }
        #[allow(
            clippy::panic_in_result_fn,
            reason = "the panic is what the test is about"
        )]
        fn generate(
            &self,
            ctx: &WorldCtx,
            chunk: Chunk,
            status: Status,
            near: &[NeighbourRef<'_>],
        ) -> Result<Chunk, String> {
            assert_ne!(chunk.pos, ChunkPos { x: 2, z: 2 }, "a bad chunk");
            self.0.generate(ctx, chunk, status, near)
        }
        fn spawn(&self, _: &WorldCtx) -> Option<(i32, i32, i32)> {
            None
        }
    }
    let mut p = providers(&Arc::new(Test { calls: 0.into() }), &Arc::default());
    p.generator = Some(Arc::new(Bad(Test { calls: 0.into() })));
    let mut w = world(p, beside());
    until(&mut w, &Pool::single(), &origin(), |w| {
        w.full(HOME).is_some() && !w.stuck.is_empty()
    });
}

#[test]
fn a_step_for_a_chunk_that_left_is_dropped() {
    let (gate, calls, open) = Gate::new();
    let mut p = providers(&Arc::new(Test { calls: 0.into() }), &Arc::default());
    p.generator = Some(gate);
    let mut s = beside();
    s.unload_delay = 1;
    let mut w = world(p, s);
    let pool = Pool::single();
    assert_eq!(until_called(&mut w, &pool, &calls), HOME);
    let far = [ChunkPos { x: 100, z: 0 }];
    for _ in 0..4 {
        w.tick(&pool, &far);
    }
    assert!(w.get(HOME).is_none());
    drop(open);
    until(&mut w, &pool, &far, settled);
    assert!(w.get(HOME).is_none(), "the result does not bring it back");
}
