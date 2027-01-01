//! The instance of a case: the flat world with the case's blocks generated into it.

use crate::common::clock::count_ticks;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockPos, Chunk, Status, StatusPlan};

use super::case::{Blocks, Case, Pos, STAND};
use crate::common::building::state;
use crate::common::flat::Flat;
use crate::common::lists::Lists;
use crate::common::logs;
use crate::common::{plugins, scene};

/// Numbers the instances, so that each has its own access lists.
static STARTED: AtomicUsize = AtomicUsize::new(0);

/// Where the origin of a case is in the world: on the stone of the flat world.
pub const ORIGIN: Pos = [0, 63, 0];

/// A position of a case in the world.
pub fn world_pos([x, y, z]: Pos) -> Pos {
    [x + ORIGIN[0], y + ORIGIN[1], z + ORIGIN[2]]
}

/// The flat world with the blocks of a case.
struct Setup {
    flat: Arc<Flat>,
    blocks: Blocks,
}

impl WorldGenerator for Setup {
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
        let mut chunk = self.flat.generate(ctx, chunk, status, near)?;
        for &(at, state) in &self.blocks {
            let [x, y, z] = world_pos(at);
            if (x.div_euclid(16), z.div_euclid(16)) == (chunk.pos.x, chunk.pos.z) {
                chunk.set_block(x, y, z, state);
            }
        }
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<BlockPos> {
        None
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.flat.dimension_types(ctx)
    }
}

pub async fn start(case: &Case) -> Instance {
    logs::capture();
    let flat = Arc::new(Flat {
        bedrock: state("bedrock").unwrap(),
        stone: state("stone").unwrap(),
        glowstone: 0,
    });
    let setup = Setup {
        flat,
        blocks: case.setup.clone(),
    };
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let spawn = [0, 1, 2].map(|i| STAND[i] + f64::from(ORIGIN[i]));
    // The player is an operator, as the recorder's is, so that it may place jigsaw blocks.
    let lists = Lists::new(&format!("case-{}", STARTED.fetch_add(1, Ordering::Relaxed)));
    let ops = lists.toml();
    let line = scene::line();
    let text = format!(
        "{ops}{line}bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [tick]\nrandom-tick-speed = 0\n[worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\nseed = \"1\"\ngenerator = \"test:case\"\n\
         spawn = [{:?}, {:?}, {:?}]\n",
        spawn[0], spawn[1], spawn[2]
    );
    let mut config = Config::from_toml(&text).unwrap();
    plugins::patient(&mut config);
    let providers = WorldProviders::default().generator("test:case", Arc::new(setup));
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap()
}
