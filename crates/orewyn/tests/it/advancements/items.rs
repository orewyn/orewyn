//! Advancements whose conditions read the components of an item (issue #1342).

use crate::common::folders::vanilla_advancements;
use std::sync::Arc;

use orewyn::instance::{Instance, WorldProviders};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BiomeRegistry, BlockPos, Chunk, Status, StatusPlan};

use super::{GROUND, earned, give_and_use, saved};
use crate::common::building::{joined, plain, world};
use crate::common::flat::{Flat, flat};
use crate::common::inventory::Player;
use crate::common::scene;
use crate::common::vanilla::biomes;

/// The flat world with the meadow biome everywhere.
struct Meadow {
    flat: Arc<Flat>,
    biomes: BiomeRegistry,
}

impl WorldGenerator for Meadow {
    fn plan(&self, ctx: &WorldCtx) -> StatusPlan {
        self.flat.plan(ctx)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        around: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let mut chunk = self.flat.generate(ctx, chunk, status, around)?;
        let meadow = self.biomes.id("minecraft:meadow").ok_or("no meadow")?;
        let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
        for y in GROUND[1] - 2..GROUND[1] + 4 {
            for z in z0..z0 + 16 {
                for x in x0..x0 + 16 {
                    chunk.set_biome(x, y, z, meadow);
                }
            }
        }
        Ok(chunk)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<BlockPos> {
        self.flat.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.flat.dimension_types(ctx)
    }
}

#[tokio::test]
async fn a_disc_in_a_jukebox_in_a_meadow_earns_sound_of_music() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let meadow = Arc::new(Meadow {
        flat: flat(),
        biomes: biomes(),
    });
    let providers = WorldProviders::default().generator("test:flat", meadow);
    let config = plain(&(scene::line() + &world("survival", 0.5, Some(&folder))));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    let mut ann = Player::new(joined(&instance, "Ann").await);
    give_and_use(&instance, &mut ann, "jukebox", "music_disc_cat").await;
    ann.wait(600).await;
    drop(ann);
    instance.shutdown().await;

    earned(
        &saved(&folder),
        "adventure/play_jukebox_in_meadows",
        "play_jukebox_in_meadows",
    );
}
