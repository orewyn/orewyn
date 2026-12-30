//! Ticks do not wait for the generator
//! ([ADR-0550](../../../docs/adr/ADR-0550-chunks-are-made-beside-the-ticks.md)).

use crate::common;
use crate::common::clock;
use orewyn_model::clock::{Clock, SystemClock};

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use common::clients::only;
use common::flat::{Flat, flat};
use common::movement::PATIENCE;
use common::worlds::join;
use orewyn::instance::{Instance, WorldProviders};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockPos, Chunk, Status, StatusPlan};

/// The flat world, whose generator waits while the latch is shut.
struct Latched {
    flat: Arc<Flat>,
    shut: Mutex<bool>,
    opened: Condvar,
}

impl Latched {
    fn set(&self, shut: bool) {
        *self.shut.lock().unwrap() = shut;
        self.opened.notify_all();
    }
}

impl WorldGenerator for Latched {
    fn plan(&self, ctx: &WorldCtx) -> StatusPlan {
        self.flat.plan(ctx)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        near: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let shut = self.shut.lock().unwrap();
        drop(self.opened.wait_while(shut, |shut| *shut).unwrap());
        self.flat.generate(ctx, chunk, status, near)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<BlockPos> {
        None
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.flat.dimension_types(ctx)
    }
}

const WORLD: &str = "[worlds]\ndefault = \"orewyn:latched\"\nview-distance = 2\n\
    [worlds.\"orewyn:latched\"]\ngenerator = \"test:latched\"\nspawn = [0.5, 130.0, 0.5]\n\
    game-mode = \"creative\"\n";

#[tokio::test]
async fn the_instance_ticks_and_answers_while_the_generator_is_blocked() {
    let generator = Arc::new(Latched {
        flat: flat(),
        shut: Mutex::new(false),
        opened: Condvar::new(),
    });
    let providers =
        WorldProviders::default().generator("test:latched", Arc::<Latched>::clone(&generator));
    let dir = only("");
    let config = common::plugins::config(&dir, WORLD);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    assert!(ann.wait_for_chunks(25, PATIENCE).await.unwrap());

    generator.set(true);
    ann.move_to(160.5, 130.0, 0.5).await.unwrap();
    let before = instance.kernel_stats().ticks();
    let started = SystemClock.now();
    while instance.kernel_stats().ticks() - before < 30 {
        let ticks = instance.kernel_stats().ticks() - before;
        let late = SystemClock.now() - started >= Duration::from_secs(2);
        assert!(!late, "{ticks} ticks in two seconds of 20 a second");
        ann.seen_for(Duration::from_millis(50)).await.unwrap();
    }
    let near = |at: &(i32, i32)| at.0 >= 8;
    assert!(!ann.chunk_positions().iter().any(near), "it is blocked");
    // A second player is let in by a tick.
    let (bob, _) = join(&instance, "Bob").await;
    drop(bob);

    generator.set(false);
    let started = clock::now();
    while ann.chunk_positions().iter().filter(|p| near(p)).count() < 25 {
        assert!(clock::since(started) < PATIENCE, "the chunks did not come");
        ann.seen_for(Duration::from_millis(50)).await.unwrap();
    }
    instance.shutdown().await;
}
