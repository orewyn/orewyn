//! A chest of a structure holds a loot table until a player opens it: then it holds what
//! vanilla rolls from that table and seed (milestone 0.5.0).

/// The maps in the loot of a chest.
mod maps;
mod preview;

use crate::common::clock::count_ticks;
use std::path::Path;
use std::sync::Arc;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::protocol::{Encode, Nbt, NbtCompound};
use orewyn::tools::testclient::Stack;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::vanilla::loot::{LootContext, LootTables, fill};
use orewyn::vanilla::worldgen::random::LegacyRandom;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockEntity, BlockPos, Chunk, Status, StatusPlan};

use crate::common;
use common::building::{item, joined, plain, state, world};
use common::flat::{Flat, flat};
use common::inventory::Player;

const TABLE: &str = "minecraft:chests/simple_dungeon";
const SEED: i64 = 42;
/// The chest sits in the floor, one block from the spawn.
pub(crate) const CHEST: [i32; 3] = [2, 62, 0];

/// The flat world with one loot chest.
pub(crate) struct WithChest(pub(crate) Arc<Flat>);

impl WorldGenerator for WithChest {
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
        let [x, y, z] = CHEST;
        if (chunk.pos.x, chunk.pos.z) == (x >> 4, z >> 4) {
            chunk.set_block(x, y, z, state("chest").unwrap());
            let mut nbt = Vec::new();
            NbtCompound::new()
                .with("id", Nbt::String("minecraft:chest".into()))
                .with("LootTable", Nbt::String(TABLE.into()))
                .with("LootTableSeed", Nbt::Long(SEED))
                .encode(&mut nbt);
            let pos = BlockPos { x, y, z };
            chunk
                .block_entities
                .make_mut()
                .insert(pos, BlockEntity { pos, nbt });
        }
        Ok(chunk)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<(i32, i32, i32)> {
        self.0.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.0.dimension_types(ctx)
    }
}

async fn start(path: &Path) -> Instance {
    start_with(path, "").await
}

/// The same with `extra` appended to the config.
pub(crate) async fn start_with(path: &Path, extra: &str) -> Instance {
    let worlds = world("survival", 0.5, Some(path));
    let config = plain(&format!("{worlds}{extra}"));
    let generator = Arc::new(WithChest(flat()));
    let providers = WorldProviders::default().generator("test:flat", generator);
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap()
}

/// What vanilla puts in the 27 slots of the chest.
fn expected() -> Vec<Option<Stack>> {
    rolled(TABLE, SEED)
}

/// What vanilla puts in the 27 slots of a container with `table` and `seed`.
pub(crate) fn rolled(table: &str, seed: i64) -> Vec<Option<Stack>> {
    let dir = common::vanilla::dir();
    let tables = LootTables::load(&dir).unwrap();
    let mut random = LegacyRandom::new(seed);
    let mut out = Vec::new();
    tables.roller().roll(
        tables.get(table).unwrap(),
        &LootContext::default(),
        &mut random,
        &mut out,
    );
    let mut slots = vec![None; 27];
    for (at, stack) in fill(out, (0..27).collect(), &mut random) {
        slots[at] = Some(Stack {
            item: item(stack.item.strip_prefix("minecraft:").unwrap()),
            count: stack.count,
            damage: 0,
        });
    }
    slots
}

pub(crate) async fn open(instance: &Instance) -> Player {
    let mut ann = Player::new(joined(instance, "Ann").await);
    ann.use_on(CHEST).await;
    ann
}

fn chest(ann: &Player) -> Vec<Option<Stack>> {
    (0..27).map(|slot| ann.screen().at(slot)).collect()
}

#[tokio::test]
async fn a_loot_chest_is_filled_once_from_its_seed() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let want = expected();
    let first = want.iter().position(Option::is_some).unwrap();

    let instance = start(&path).await;
    let mut ann = open(&instance).await;
    assert_eq!(chest(&ann), want);
    // Take one stack out, so that a second roll would show.
    let slot = i16::try_from(first).unwrap();
    ann.click(ann.window(), slot, 0, ContainerInput::QuickMove)
        .await;
    ann.until(|ann| ann.screen().at(first).is_none()).await;
    ann.close().await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&path).await;
    let ann = open(&instance).await;
    let mut left = want;
    left[first] = None;
    assert_eq!(chest(&ann), left);
    instance.shutdown().await;
}
