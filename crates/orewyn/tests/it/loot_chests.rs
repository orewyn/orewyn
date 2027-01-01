//! A chest of a structure holds a loot table, which a plugin that claims it or a data pack
//! meets (milestone 0.5.0). The rolls are vanilla's.

/// The maps in the loot of a chest.
mod maps;
mod preview;

use std::sync::Arc;

use orewyn::protocol::{Encode, Nbt, NbtCompound};
use orewyn::tools::testclient::Stack;
use orewyn::vanilla::loot::{LootContext, LootTables, fill};
use orewyn::vanilla::worldgen::random::LegacyRandom;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockEntity, BlockPos, Chunk, Status, StatusPlan};

use crate::common;
use common::building::{item, state};
use common::flat::Flat;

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

    fn spawn(&self, ctx: &WorldCtx) -> Option<BlockPos> {
        self.0.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.0.dimension_types(ctx)
    }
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
