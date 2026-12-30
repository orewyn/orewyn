//! A step that fails is tried again, and holds up only the chunks that need it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockPos, Chunk, ChunkPos, Status, StatusPlan};

use super::mock::{Memory, Test};
use super::{Providers, run, settings, world};
use crate::kernel::tick::pool::Pool;
use orewyn_contracts::logs::{self, Quote};

/// The mock generator, but the last step of the chunk 0 0 always fails.
struct Flaky {
    inner: Test,
    failed: AtomicUsize,
}

impl WorldGenerator for Flaky {
    fn plan(&self, ctx: &WorldCtx) -> StatusPlan {
        self.inner.plan(ctx)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        if chunk.pos == (ChunkPos { x: 0, z: 0 }) && status == Status::Features {
            self.failed.fetch_add(1, Ordering::Relaxed);
            return Err("bad chunk".to_owned());
        }
        self.inner.generate(ctx, chunk, status, neighbours)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<BlockPos> {
        self.inner.spawn(ctx)
    }

    fn plugin(&self) -> Option<&str> {
        Some("t:flaky-chunk")
    }
}

fn flaky() -> (Arc<Flaky>, Providers) {
    let generator = Arc::new(Flaky {
        inner: Test {
            calls: AtomicUsize::new(0),
        },
        failed: AtomicUsize::new(0),
    });
    let providers = Providers {
        generator: Some(Arc::<Flaky>::clone(&generator)),
        storage: Some(Arc::new(Memory::default())),
        ..Providers::default()
    };
    (generator, providers)
}

#[test]
fn a_chunk_that_keeps_failing_waits_and_holds_up_only_what_needs_it() {
    let (generator, providers) = flaky();
    let mut w = world(providers, settings());
    let pool = Pool::new(1).unwrap();
    let origin = ChunkPos { x: 0, z: 0 };
    run(&mut w, &pool, &[origin], 200);
    // At once, then after 1, 2 and 4 seconds of ticks.
    let tries = generator.failed.load(Ordering::Relaxed);
    assert!((4..=6).contains(&tries), "{tries} tries in 200 ticks");
    assert!(w.held_up(origin));
    let beside = ChunkPos { x: 1, z: 0 };
    assert!(w.full(beside).is_some(), "its neighbour is made");
    assert!(!w.held_up(beside));
}

/// The lines with the errors of a plugin run out; the alert of a stuck chunk still comes.
#[test]
fn a_plugin_whose_errors_are_left_out_still_raises_the_alert() {
    while logs::quote("t:flaky-chunk", Quote::Fault, "spent").is_some() {}
    let sink = Sink::default();
    let to = sink.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || to.clone())
        .finish();
    let mut w = world(flaky().1, settings());
    let pool = Pool::new(1).unwrap();
    tracing::subscriber::with_default(subscriber, || {
        run(&mut w, &pool, &[ChunkPos { x: 0, z: 0 }], 200);
    });
    let printed = String::from_utf8(sink.0.lock().unwrap().clone()).unwrap();
    assert!(printed.contains("a chunk keeps failing"), "{printed}");
}

/// An output that keeps what is written.
#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
