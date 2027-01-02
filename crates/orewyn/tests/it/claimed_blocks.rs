//! Blocks that a plugin claims: wheat grows by the random ticks of `test:crops` in front of a
//! client, carrots keep the rule of the core, and two claims of one pair stop the start
//! ([ADR-0561](../../../../docs/adr/ADR-0561-plugins-give-blocks-their-behaviour.md)).

mod built;
mod chain;
mod composter;
mod cut;
mod dispense;
mod entities;
mod late;
mod moving;
mod ordered;
mod sources;
mod stations;
mod timing;

use crate::common::clock::count_ticks;
use std::sync::Arc;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::TestClient;
use orewyn_shared::world::Chunk;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockPos, Status, StatusPlan};

use crate::common::building::{joined, state, state_of, world};
use crate::common::flat::Flat;
use crate::common::logs;
use crate::common::plugins::{Dir, config, stage, try_start};
use crate::common::scene;
use crate::common::worlds::seen;

const WHEAT: [[i32; 3]; 2] = [[3, 63, 0], [-6, 63, 5]];
const CARROTS: [i32; 3] = [5, 63, 2];

/// Flat stone with crops on wet farmland.
struct Field {
    stone: Flat,
}

impl WorldGenerator for Field {
    fn plan(&self, ctx: &WorldCtx) -> StatusPlan {
        self.stone.plan(ctx)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let mut chunk = self.stone.generate(ctx, chunk, status, neighbours)?;
        let crops = [
            (WHEAT[0], "wheat"),
            (WHEAT[1], "wheat"),
            (CARROTS, "carrots"),
        ];
        for ([x, y, z], name) in crops {
            if (x >> 4, z >> 4) == (chunk.pos.x, chunk.pos.z) {
                let farmland = state_of("farmland[moisture=7]").unwrap();
                chunk.set_block(x, y - 1, z, farmland);
                chunk.set_block(x, y, z, state_of(name).unwrap());
            }
        }
        Ok(chunk)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<BlockPos> {
        self.stone.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.stone.dimension_types(ctx)
    }
}

fn crops(id: &str) -> String {
    format!(
        "id = \"{id}\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:blocks/write\", \"host:log/write\", \"host:players/state\", \"host:display/write\", \"host:progress/write\"]\n\
         [blocks]\n\"minecraft:wheat\" = [\"random-tick\"]\n"
    )
}

fn extra(speed: u32) -> String {
    format!(
        "{}[tick]\nrandom-tick-speed = {speed}\n",
        world("creative", 0.5, None)
    )
}

async fn start(dir: &Dir) -> Instance {
    logs::capture();
    let field = Field {
        stone: Flat {
            bedrock: state("bedrock").unwrap(),
            stone: state("stone").unwrap(),
            glowstone: 0,
        },
    };
    let providers = WorldProviders::default().generator("test:flat", Arc::new(field));
    let config = config(dir, &extra(0));
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

/// Waits until the client sees `want` at `at`, for at most 60 seconds.
async fn sees(client: &mut TestClient, [x, y, z]: [i32; 3], want: &str) {
    let want = state_of(want);
    for _ in 0..600 {
        if client.block_at(x, y, z) == want {
            return;
        }
        seen(client, 100).await;
    }
    panic!(
        "at {x} {y} {z}: {:?}, not {want:?}",
        client.block_at(x, y, z)
    );
}

#[tokio::test]
async fn a_claimed_crop_grows_by_the_random_ticks_of_its_plugin() {
    let dir = scene::add(stage(&[("orewyn_test_crops", &[crops("test:crops")])]));
    let instance = start(&dir).await;
    let mut ann = joined(&instance, "Ann").await;
    // Random ticks start only now: their load can keep the chunks from the joining player.
    scene::gamerule(&instance, "random_tick_speed", 4096);
    for at in WHEAT {
        sees(&mut ann, at, "wheat[age=7]").await;
    }
    // Nothing grows the carrots, which nobody claims.
    assert_eq!(
        ann.block_at(CARROTS[0], CARROTS[1], CARROTS[2]),
        state_of("carrots[age=0]")
    );
    // The plugin grew the wheat, not the core: it said so.
    assert!(
        logs::has_line(&["crops ripened a wheat"]),
        "{:#?}",
        logs::lines()
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn two_claims_of_one_pair_stop_the_start_and_name_both() {
    let manifests = [crops("test:crops"), crops("test:rival")];
    let dir = stage(&[("orewyn_test_crops", &manifests)]);
    let error = try_start(&dir, "", Vec::new())
        .await
        .err()
        .expect("the start is refused");
    let text = format!("{error:#}");
    assert!(
        text.contains("test:crops and test:rival both claim the random-tick of minecraft:wheat"),
        "{text}"
    );
}
