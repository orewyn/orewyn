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
use common::scene;
use common::worlds::{join, until, watch};
use orewyn::instance::{Instance, WorldProviders};
use orewyn::protocol::{Encode, Nbt, NbtCompound};
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Dropped, Seen, Stack, TestClient};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockPos, CartKind, Chunk, SavedCart, Status, StatusPlan};

use crate::vehicles::minecarts::spawned;

const CHEST: [i32; 3] = [2, 63, 0];
const HOPPER: [i32; 3] = [2, 62, 0];
const IGLOO: &str = "minecraft:chests/igloo_chest";
const DUNGEON: &str = "{LootTable:\"minecraft:chests/simple_dungeon\",LootTableSeed:42L}";

fn claimant() -> Dir {
    plugins::package_of("orewyn_test_loot_fill")
}

async fn start() -> (Instance, Player) {
    let instance = start_plugins(&scene::add(claimant()), &world("creative", 0.5, None)).await;
    let ann = Player::new(joined(&instance, "Ann").await);
    (instance, ann)
}

fn screen(ann: &Player) -> Vec<Option<Stack>> {
    (0..27).map(|slot| ann.screen().at(slot)).collect()
}

/// Waits until the client sees `block` at `at`.
async fn placed(ann: &mut Player, [x, y, z]: [i32; 3], block: &str) {
    let want = common::building::state_of(block);
    ann.until(|p| p.client.block_at(x, y, z) == want).await;
}

/// Waits until the open container holds what the plugin fills it with.
async fn filled(ann: &mut Player) {
    let want = rolled(IGLOO, 42);
    ann.until(|p| p.open.is_some() && screen(p) == want).await;
    assert_eq!(screen(ann), want);
}

/// The stacks that dropped.
fn drops(got: &[Seen]) -> Vec<Stack> {
    got.iter()
        .filter_map(|s| match s {
            Seen::Dropped(Dropped::Item(_, stack)) => Some(*stack),
            _ => None,
        })
        .collect()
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
    scene::block(&instance, CHEST, &format!("chest{DUNGEON}"));
    placed(&mut ann, CHEST, "chest").await;
    ann.use_on(CHEST).await;
    filled(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_destroyed_chest_drops_what_the_plugin_says() {
    let (instance, mut ann) = start().await;
    scene::block(&instance, CHEST, &format!("chest{DUNGEON}"));
    placed(&mut ann, CHEST, "chest").await;
    let mut want = items(rolled(IGLOO, 42).iter().flatten());
    // The chest itself drops too.
    want.push(common::building::item("chest"));
    want.sort_unstable();
    want.dedup();
    // No call of a command plugin breaks a block, so this stays a command until they go.
    let [x, y, z] = CHEST;
    instance.command(&format!("setblock {x} {y} {z} air destroy"));
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let all = |got: &[Seen]| items(&drops(got)) == want;
    let mut got = until(&mut ann.client, read, all).await;
    // Anything more that dropped is on its way before these words.
    scene::tell(&instance, "Ann", "done");
    let done = Seen::Message("done".to_owned());
    got.extend(until(&mut ann.client, read, |got| got.contains(&done)).await);
    assert_eq!(items(&drops(&got)), want, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hopper_takes_what_the_plugin_says() {
    let (instance, mut ann) = start().await;
    scene::block(&instance, HOPPER, "hopper");
    scene::block(&instance, CHEST, &format!("chest{DUNGEON}"));
    placed(&mut ann, CHEST, "chest").await;
    ann.use_on(HOPPER).await;
    // Three items, as many as it takes in a second or so.
    ann.until(|p| {
        let slots = p.open.iter().flat_map(|s| &s.slots);
        let held = slots.filter(|s| s.0 < 5).map(|s| s.1.count);
        held.sum::<i32>() >= 3
    })
    .await;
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
                riders: Vec::new(),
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
    let dir = scene::add(claimant());
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let providers = WorldProviders::default().generator("test:flat", Arc::new(WithCart(flat())));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    // A second cart would come before the cow that `watch` summons.
    let got = watch(&instance, &mut ann, |got| !spawned(got).is_empty()).await;
    let [(cart, _), _cow] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    let mut ann = Player::new(ann);
    ann.client
        .use_entity(cart, InteractionHand::MainHand)
        .await
        .unwrap();
    filled(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_fills_a_container_from_the_table_and_seed_that_it_names() {
    let (instance, mut ann) = start().await;
    scene::block(&instance, HOPPER, "chest");
    placed(&mut ann, HOPPER, "chest").await;
    ann.client.command("fillchest").await.unwrap();
    ann.until_said(|_, said| said.iter().any(|m| m == "filled"))
        .await;
    ann.use_on(HOPPER).await;
    filled(&mut ann).await;
    instance.shutdown().await;
}
