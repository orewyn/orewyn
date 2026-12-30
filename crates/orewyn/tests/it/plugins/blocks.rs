//! `host:blocks`: a plugin reads the blocks, biomes and heights of loaded chunks (milestone 0.1.0),
//! fetches chunks that are not loaded, and sets blocks in bounded batches (milestone 0.2.1).

use crate::common;
use crate::common::clock;
use crate::common::clock::count_ticks;
use orewyn::model::world_storage::{WorldMeta, WorldStorage};
use orewyn_shared::world::provider::OldChunks;

use common::clients::only;
use common::plugins;
use common::worlds::{join, nothing_for, seen, seen_until};
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::{Seen, TestClient};
use orewyn_shared::world::{
    BlockEntity, BlockPos, Chunk, ChunkPos, Dimension, DimensionType, Formats, SectionLight,
    Status, Strategy,
};
use std::sync::Arc;
use std::time::Duration;

/// The world that `test:far` stores. The instance keeps files of its own under `path`,
/// so the caller gives a temporary folder.
fn worlds(path: &std::path::Path) -> String {
    format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
         generator = \"test:flat\"\nstorage = \"test:far\"\npath = {:?}\n",
        path.display()
    )
}

/// Stores one chunk, far from every player: glowstone with a block entity and full light.
struct Far;

impl OldChunks for Far {}

impl WorldStorage for Far {
    fn open(&self, _: &str, _: &str, _: &DimensionType) -> Result<WorldMeta, String> {
        Ok(WorldMeta::default())
    }

    fn load(&self, _: &str, at: &[ChunkPos]) -> Result<Vec<Option<Chunk>>, String> {
        Ok(at
            .iter()
            .map(|p| (*p == ChunkPos { x: 1000, z: 1000 }).then(|| far(*p)))
            .collect())
    }

    fn save(&self, _: &str, _: &[Chunk]) -> Result<(), String> {
        Ok(())
    }

    fn close(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

fn far(pos: ChunkPos) -> Chunk {
    let registry = common::flat::registry();
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: registry.global_bits(),
        },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    let mut chunk = Chunk::empty(pos, Dimension::OVERWORLD, formats, 0, 0);
    chunk.status = Status::Full;
    let glowstone = registry
        .state_id("minecraft:glowstone", &[])
        .expect("a block of the report");
    let _ = chunk.set_block(16_000, 0, 16_000, glowstone);
    let at = BlockPos {
        x: 16_000,
        y: 0,
        z: 16_000,
    };
    let entity = BlockEntity {
        pos: at,
        nbt: vec![10, 0],
    };
    chunk.block_entities.make_mut().insert(at, entity);
    let light = chunk.light.make_mut();
    for layer in [&mut light.sky, &mut light.block] {
        layer.fill(SectionLight::Uniform(15));
    }
    chunk
}

/// The messages up to the one that starts with `last`, which no other message follows.
async fn messages_until(client: &mut TestClient, last: &str) -> Vec<String> {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut got: Vec<Seen> = Vec::new();
    while !got
        .iter()
        .any(|s| matches!(s, Seen::Message(m) if m.starts_with(last)))
    {
        assert!(clock::now() < deadline, "no `{last}` in {got:?}");
        got.extend(seen(client, 100).await);
    }
    nothing_for(client, 300, |s| matches!(s, Seen::Message(_))).await;
    got.into_iter()
        .filter_map(|s| match s {
            Seen::Message(m) => Some(m),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_plugin_reads_blocks_heights_and_biomes_of_loaded_chunks() {
    let dir = only("test:blocks");
    let saved = tempfile::tempdir().unwrap();
    let config = plugins::config(&dir, &worlds(saved.path()));
    let providers = WorldProviders::default()
        .generator("test:flat", common::flat::flat())
        .storage("test:far", Arc::new(Far));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let (mut client, _) = join(&instance, "Ann").await;
    let said = messages_until(&mut client, "after ").await;
    assert_eq!(
        said,
        [
            "floor Some(\"minecraft:bedrock\")",
            "stone at 0: true",
            "far Some(None)",
            "height Some(Some(63))",
            "biomes 1",
            "bad true",
            "wrote true, unseen true, over the limit: Some(Error { message: \"a plugin writes at most 32768 blocks and \
             biomes in one tick; 1 so far and 32768 more asked\", cluster: None })",
            "fetched Ok([true, false]) Some(\"minecraft:glowstone\")",
            "light Some([Some(Light { sky: 15, block: 15 })]), entities Some(1)",
            "written Some(\"minecraft:air\")",
            "after Some(None)",
        ]
    );
    let air = common::flat::registry().state_id("minecraft:air", &[]);
    // The block may come after what the plugin says of it.
    seen_until(&mut client, |c, _| c.block_at(5, 62, 5) == air).await;
    assert_eq!(client.block_at(5, 62, 5), air);
    instance.shutdown().await;
}
