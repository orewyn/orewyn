//! A client that flies faster than its world loads is not set back, as in
//! vanilla ([ADR-0190](../../../docs/adr/ADR-0190-moves-into-unloaded-chunks-count.md)).

use crate::common;
use crate::common::clock::count_ticks;

use std::sync::Arc;

use common::clients::only;
use common::flat::{Flat, flat};
use common::movement::{PATIENCE, setbacks, teleport, walk_until};
use common::worlds::{join, round_trip};
use orewyn::instance::{Instance, WorldProviders};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockPos, Chunk, Status, StatusPlan};

/// The flat world, whose chunks from `x = 32` on never load: what a client
/// sees of a world that is still generating.
struct Frontier(Arc<Flat>);

impl WorldGenerator for Frontier {
    fn plan(&self, ctx: &WorldCtx) -> StatusPlan {
        self.0.plan(ctx)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        near: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        if chunk.pos.x >= 2 {
            return Err("not generated yet".to_owned());
        }
        self.0.generate(ctx, chunk, status, near)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<BlockPos> {
        None
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.0.dimension_types(ctx)
    }
}

const WORLD: &str = "[worlds]\ndefault = \"orewyn:frontier\"\nview-distance = 2\n\
    [worlds.\"orewyn:frontier\"]\ngenerator = \"test:frontier\"\nphysics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\n\
    spawn = [0.5, 130.0, 0.5]\ngame-mode = \"creative\"\n";

#[tokio::test]
async fn flying_into_chunks_that_are_still_loading_does_not_set_back() {
    let providers =
        WorldProviders::default().generator("test:frontier", Arc::new(Frontier(flat())));
    let dir = only("");
    let config = common::plugins::config(&dir, WORLD);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    // The 5 x 5 view without its column beyond the frontier.
    assert!(ann.wait_for_chunks(20, PATIENCE).await.unwrap());
    // The client has read what the join sends, such as where it stands.
    round_trip(&mut ann, "Ann").await;

    // East over the frontier, then a jump too far. The one setback is from where the flight
    // ended: no move of the flight was refused, and every one counted.
    let east = [8.5, 16.5, 24.5, 32.5, 40.5, 48.5, 148.5].map(|x| [x, 130.0, 0.5]);
    let got = walk_until(&mut ann, &east, teleport).await;
    assert_eq!(
        setbacks(&mut ann, &got).await,
        [(48.5, 130.0, 0.5)],
        "{got:?}"
    );
    instance.shutdown().await;
}
