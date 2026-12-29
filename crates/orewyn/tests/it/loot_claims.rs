//! A plugin that claims the loot of containers: `test:loot-fill` is asked before a chest or a
//! chest cart gets its items, and fills a container itself.

use std::sync::Arc;

use crate::common;
use crate::common::clock::count_ticks;
use crate::loot_chests::rolled;

use common::building::{joined, start_plugins, world};
use common::flat::{Flat, flat};
use common::inventory::Player;
use common::plugins::{self, Dir};
use common::worlds::{join, seen};
use orewyn::instance::{Instance, WorldProviders};
use orewyn::protocol::{Encode, Nbt, NbtCompound};
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Dropped, Seen, Stack};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockPos, CartKind, Chunk, SavedCart, Status, StatusPlan};

use crate::vehicles::minecarts::{others, spawned};

const CHEST: [i32; 3] = [2, 63, 0];
const HOPPER: [i32; 3] = [2, 62, 0];
const IGLOO: &str = "minecraft:chests/igloo_chest";
const DUNGEON: &str = "{LootTable:\"minecraft:chests/simple_dungeon\",LootTableSeed:42L}";

/// The plugin, without the loot of the core.
fn claimant() -> Dir {
    let mut dir = plugins::package_of("orewyn_test_loot_fill");
    dir.toggles.push(("vanilla:loot".to_owned(), false));
    dir
}

async fn start() -> (Instance, Player) {
    let instance = start_plugins(&claimant(), &world("creative", 0.5, None)).await;
    let ann = Player::new(joined(&instance, "Ann").await);
    (instance, ann)
}

fn screen(ann: &Player) -> Vec<Option<Stack>> {
    (0..27).map(|slot| ann.screen().at(slot)).collect()
}

/// The items of `stacks`, each once.
fn items<'a>(stacks: impl IntoIterator<Item = &'a Stack>) -> Vec<i32> {
    let mut items: Vec<_> = stacks.into_iter().map(|s| s.item).collect();
    items.sort_unstable();
    items.dedup();
    items
}

#[tokio::test]
async fn an_opened_chest_gets_what_the_plugin_that_claims_its_loot_says() {
    let (instance, mut ann) = start().await;
    instance.command(&format!("setblock 2 63 0 chest{DUNGEON}"));
    ann.wait(500).await;
    ann.use_on(CHEST).await;
    assert_eq!(screen(&ann), rolled(IGLOO, 42));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_destroyed_chest_drops_what_the_plugin_says() {
    let (instance, mut ann) = start().await;
    instance.command(&format!("setblock 2 63 0 chest{DUNGEON}"));
    ann.wait(500).await;
    instance.command("setblock 2 63 0 air destroy");
    let got = seen(&mut ann.client, 1500).await;
    let dropped: Vec<Stack> = got
        .iter()
        .filter_map(|s| match s {
            Seen::Dropped(Dropped::Item(_, stack)) => Some(*stack),
            _ => None,
        })
        .collect();
    let mut want = items(rolled(IGLOO, 42).iter().flatten());
    // The chest itself drops too.
    want.push(common::building::item("chest"));
    want.sort_unstable();
    want.dedup();
    assert_eq!(items(&dropped), want, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hopper_takes_what_the_plugin_says() {
    let (instance, mut ann) = start().await;
    instance.command("setblock 2 62 0 hopper");
    instance.command(&format!("setblock 2 63 0 chest{DUNGEON}"));
    ann.wait(1500).await;
    ann.use_on(HOPPER).await;
    let held: Vec<Stack> = (0..5).filter_map(|slot| ann.screen().at(slot)).collect();
    assert!(!held.is_empty());
    let loot = items(rolled(IGLOO, 42).iter().flatten());
    assert!(
        items(&held).iter().all(|item| loot.contains(item)),
        "{held:?}"
    );
    instance.shutdown().await;
}

/// The flat world with a chest cart that has a loot table, as a mineshaft has.
struct WithCart(Arc<Flat>);

impl WorldGenerator for WithCart {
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
        let mut chunk = self.0.generate(ctx, chunk, status, near)?;
        if (chunk.pos.x, chunk.pos.z) == (0, 0) {
            let mut nbt = Vec::new();
            NbtCompound::new()
                .with(
                    "LootTable",
                    Nbt::String("minecraft:chests/simple_dungeon".into()),
                )
                .with("LootTableSeed", Nbt::Long(42))
                .encode(&mut nbt);
            chunk.minecarts = Some(vec![SavedCart {
                kind: CartKind::Chest,
                position: [2.5, 63.0, 1.5].into(),
                motion: [0.0; 3].into(),
                rotation: [0.0; 2].into(),
                flipped: false,
                nbt,
            }]);
        }
        Ok(chunk)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<BlockPos> {
        self.0.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.0.dimension_types(ctx)
    }
}

#[tokio::test]
async fn a_chest_cart_gets_what_the_plugin_says() {
    common::logs::capture();
    let dir = claimant();
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let providers = WorldProviders::default().generator("test:flat", Arc::new(WithCart(flat())));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = others(&mut ann, 3000).await;
    let [(cart, _)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    let mut ann = Player::new(ann);
    ann.client
        .use_entity(cart, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.until(|p| p.open.is_some()).await;
    ann.wait(500).await;
    assert_eq!(screen(&ann), rolled(IGLOO, 42));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_fills_a_container_from_the_table_and_seed_that_it_names() {
    let (instance, mut ann) = start().await;
    instance.command("setblock 2 62 0 chest");
    ann.wait(500).await;
    ann.client.command("fillchest").await.unwrap();
    ann.wait(1000).await;
    ann.use_on(HOPPER).await;
    assert_eq!(screen(&ann), rolled(IGLOO, 42));
    instance.shutdown().await;
}
