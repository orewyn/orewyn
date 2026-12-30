//! A native flat generator for tests: bedrock at the bottom of the dimension and 126 blocks of
//! stone above it. Without sky light, each chunk also has a glowstone lamp on the floor.

use crate::common::clock::count_ticks;
use std::path::Path;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::{LoginOutcome, TestClient};

use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{
    BlockPos, BlockRegistry, Chunk, DimensionType, HeightmapKind, Status, StatusPlan,
};

/// An instance's config for one world of `storage` at `path`, which this generator makes.
pub fn config(storage: &str, path: &Path) -> Config {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\nstorage = \"{storage}\"\n\
         path = {:?}\n",
        path.display()
    );
    super::clock::fast(Config::from_toml(&text).expect("test config"))
}

/// Runs the world with a flat generator of these blocks, and returns the blocks that a client
/// sees at (5, -64, 5) and (5, 0, 5).
pub async fn visit(storage: &str, path: &Path, flat: Arc<Flat>) -> [Option<u32>; 2] {
    let providers = WorldProviders::default().generator("test:flat", flat);
    let instance = Instance::start_full(&config(storage, path), Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    assert!(matches!(
        client.login("Steve", |_, _| {}).await.unwrap(),
        LoginOutcome::Finished(_)
    ));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    let got = client
        .wait_for_chunks(25, Duration::from_secs(30))
        .await
        .unwrap();
    assert!(got, "{:#?}", super::logs::lines());
    let seen = [client.block_at(5, -64, 5), client.block_at(5, 0, 5)];
    drop(client);
    instance.shutdown().await;
    seen
}

/// Starts an instance of `config` whose `test:flat` generator is [`flat`].
pub async fn start(config: &Config) -> Instance {
    let providers = WorldProviders::default().generator("test:flat", flat());
    Instance::start_full(config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

pub struct Flat {
    pub bedrock: u32,
    pub stone: u32,
    pub glowstone: u32,
}

/// The block states of the vanilla report in `data/vanilla`, read once in a test.
pub fn registry() -> BlockRegistry {
    static REGISTRY: LazyLock<BlockRegistry> = LazyLock::new(|| {
        let path = super::vanilla::dir().join("reports/blocks.json");
        let text = std::fs::read_to_string(path).expect("run `cargo xtask extract-data`");
        BlockRegistry::from_report(&text).expect("the block report")
    });
    REGISTRY.clone()
}

pub fn flat() -> Arc<Flat> {
    let r = registry();
    let id = |n: &str| r.state_id(n, &[]).expect("a block of the report");
    Arc::new(Flat {
        bedrock: id("minecraft:bedrock"),
        stone: id("minecraft:stone"),
        glowstone: id("minecraft:glowstone"),
    })
}

impl WorldGenerator for Flat {
    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        StatusPlan::single(Status::Features)
    }

    fn generate(
        &self,
        _: &WorldCtx,
        mut chunk: Chunk,
        status: Status,
        _: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
        let bottom = chunk.dimension.min_y;
        for y in bottom..=bottom + 126 {
            let state = if y == bottom {
                self.bedrock
            } else {
                self.stone
            };
            for z in 0..16 {
                for x in 0..16 {
                    chunk.set_block(x0 + x, y, z0 + z, state);
                }
            }
        }
        if !chunk.dimension.sky_light {
            chunk.set_block(x0 + 8, bottom + 127, z0 + 8, self.glowstone);
        }
        for kind in [
            HeightmapKind::WorldSurface,
            HeightmapKind::OceanFloor,
            HeightmapKind::MotionBlocking,
            HeightmapKind::MotionBlockingNoLeaves,
        ] {
            chunk.heightmaps.set_map(kind, [127; 256]);
        }
        chunk.status = status;
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<BlockPos> {
        Some([0, 63, 0].into())
    }

    fn dimension_types(&self, _: &WorldCtx) -> Result<Vec<String>, String> {
        Ok(vec![
            DimensionType::OVERWORLD.to_owned(),
            DimensionType::THE_NETHER.to_owned(),
            DimensionType::THE_END.to_owned(),
        ])
    }
}
