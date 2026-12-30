//! A map in a structure's loot points to its structure.

use std::sync::Arc;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{MapPicture, Stack};
use orewyn_shared::world::provider::{Found, NeighbourRef, Sought, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockPos, Chunk, Status, StatusPlan};

use crate::common;
use crate::common::clock::count_ticks;
use common::building::{item, joined, plain, registry_id, world};
use common::flat::{Flat, flat};
use common::inventory::Player;
use common::plugins;

const CHEST: [i32; 3] = [2, 63, 0];
const MAP_CHEST: &str = "{LootTable:\"minecraft:chests/shipwreck_map\",LootTableSeed:42L}";

/// The flat world, whose only buried treasure is at 1000, 1000.
struct WithTreasure(Arc<Flat>);

impl WorldGenerator for WithTreasure {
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
        self.0.generate(ctx, chunk, status, near)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<BlockPos> {
        self.0.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.0.dimension_types(ctx)
    }

    fn find(&self, _: &WorldCtx, sought: Sought<'_>, _: BlockPos) -> Result<Option<Found>, String> {
        let treasure = Sought::Structure("#minecraft:on_treasure_maps");
        Ok((sought == treasure).then(|| Found {
            id: "minecraft:buried_treasure".to_owned(),
            at: [1000, 90, 1000].into(),
        }))
    }
}

/// Opens a shipwreck's map chest, takes what is in it and waits for the map to show the
/// treasure.
async fn takes_the_treasure_map(config: &str, plugin: bool) {
    let dir = plugin.then(|| {
        let mut dir = plugins::package_of("orewyn_test_loot_fill");
        dir.toggles.push(("vanilla:loot".to_owned(), false));
        dir
    });
    let config = dir
        .as_ref()
        .map_or_else(|| plain(config), |d| plugins::config(d, config));
    let generator = Arc::new(WithTreasure(flat()));
    let providers = WorldProviders::default().generator("test:flat", generator);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command(&format!("setblock 2 63 0 chest{MAP_CHEST}"));
    ann.wait(500).await;
    ann.use_on(CHEST).await;

    let map = item("buried_treasure_map");
    let holds_map = |s: &Option<Stack>| s.as_ref().is_some_and(|s| s.item == map);
    ann.until(|ann| (0..27).any(|slot| holds_map(&ann.screen().at(slot))))
        .await;
    let slot = (0..27).find(|&s| holds_map(&ann.screen().at(s))).unwrap();
    let slot = i16::try_from(slot).unwrap();
    ann.click(ann.window(), slot, 0, ContainerInput::QuickMove)
        .await;

    let cross = registry_id("map_decoration_type", "red_x");
    let mut picture = MapPicture::default();
    crate::containers::maps::until(&mut ann.client, &mut picture, |p| {
        p.markers.iter().any(|m| m.decoration_type.0 == cross)
    })
    .await;
    let mark = picture
        .markers
        .iter()
        .find(|m| m.decoration_type.0 == cross);
    // The treasure is 88 blocks west and north of the middle of its map of scale 1.
    assert_eq!(mark.map(|m| (m.x, m.y)), Some((-87, -87)));
    assert_eq!(picture.scale, 1);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_treasure_map_of_a_chest_points_to_the_treasure() {
    takes_the_treasure_map(&world("survival", 0.5, None), false).await;
}

#[tokio::test]
async fn a_treasure_map_of_a_claimed_chest_points_to_the_treasure() {
    takes_the_treasure_map(&world("survival", 0.5, None), true).await;
}
