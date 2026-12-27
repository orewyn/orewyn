//! The time that players stay near a chunk is counted, saved, and makes its local difficulty
//! grow, which a plugin reads.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::path::Path;
use std::sync::Arc;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::{Seen, TestClient};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{Chunk, Status, StatusPlan};

use crate::common;
use crate::common::flat::{Flat, config, flat};
use crate::common::lists::Lists;
use crate::common::movement::PATIENCE;
use crate::common::plugins;
use crate::common::worlds::{join, seen};

/// The flat world, with half of the time after which a chunk adds no more.
struct Stayed(Arc<Flat>);

impl WorldGenerator for Stayed {
    fn plan(&self, ctx: &WorldCtx) -> StatusPlan {
        self.0.plan(ctx)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<(i32, i32, i32)> {
        self.0.spawn(ctx)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let mut chunk = self.0.generate(ctx, chunk, status, neighbours)?;
        chunk
            .set_inhabited_time(1_800_000)
            .map_err(|e| e.to_string())?;
        Ok(chunk)
    }
}

/// Saves a world whose chunks have the time of [`Stayed`].
async fn save_inhabited_world(path: &Path) {
    let providers = WorldProviders::default().generator("test:flat", Arc::new(Stayed(flat())));
    let instance =
        Instance::start_full(&config("vanilla:anvil", path), Vec::new(), None, &providers)
            .await
            .expect("instance starts");
    let (mut client, _) = join(&instance, "Ann").await;
    assert!(client.wait_for_chunks(25, PATIENCE).await.unwrap());
    drop(client);
    instance.shutdown().await;
}

async fn local_difficulty(client: &mut TestClient) -> f64 {
    client.command("localdifficulty").await.unwrap();
    let all = seen(client, 3000).await;
    for seen in &all {
        if let Seen::Message(text) = seen
            && let Some(number) = text.strip_prefix("local ")
        {
            return number.parse().unwrap();
        }
    }
    panic!("no answer: {all:#?} {:#?}", common::logs::lines());
}

#[tokio::test]
async fn the_time_near_a_chunk_is_counted_saved_and_raises_its_local_difficulty() {
    common::logs::capture();
    let lists = Lists::new("local-difficulty");
    let world = lists.path("world");
    save_inhabited_world(Path::new(&world)).await;
    let toml = format!(
        "{}[worlds]\ndefault = \"orewyn:world\"\n[worlds.\"orewyn:world\"]\n\
         difficulty = \"hard\"\nstorage = \"vanilla:anvil\"\npath = {world:?}\n",
        lists.toml()
    );
    let dir = plugins::package_of("orewyn_test_world_settings").toggle("test:settings", false);

    let instance = plugins::start(&dir, &toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert!(ann.wait_for_chunks(25, PATIENCE).await.unwrap());
    // Hard on the first days: 3 * (0.75 + time / 3,600,000), so 3.75 from the saved time.
    let first = local_difficulty(&mut ann).await;
    assert!((3.75..3.76).contains(&first), "{first}");
    seen(&mut ann, 3000).await;
    let later = local_difficulty(&mut ann).await;
    assert!(later > first, "{first} {later}");
    drop(ann);
    instance.shutdown().await;

    let instance = plugins::start(&dir, &toml).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert!(ann.wait_for_chunks(25, PATIENCE).await.unwrap());
    let saved = local_difficulty(&mut ann).await;
    assert!(saved >= later, "{later} {saved}");
    instance.shutdown().await;
}
