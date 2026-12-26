//! A step that fails is tried again, and holds up only the chunks that need it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{Chunk, ChunkPos, Status, StatusPlan};

use super::mock::{Memory, Test};
use super::{Providers, run, settings, world};
use crate::kernel::tick::pool::Pool;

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

    fn spawn(&self, ctx: &WorldCtx) -> Option<(i32, i32, i32)> {
        self.inner.spawn(ctx)
    }
}

#[test]
fn a_chunk_that_keeps_failing_waits_and_holds_up_only_what_needs_it() {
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
