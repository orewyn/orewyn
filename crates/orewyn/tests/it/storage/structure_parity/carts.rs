//! The chest minecarts inside structure pieces, orewyn's against those that vanilla spawned.

use std::collections::BTreeSet;

use orewyn::storage::anvil::Regions;
use orewyn::storage::anvil::entity::{Entity, EntityChunk};
use orewyn::vanilla::worldgen::features::FeatureWorld;
use orewyn::vanilla::worldgen::features::StructureEntity;
use orewyn::vanilla::worldgen::structure::BBox;
use orewyn::wire::Nbt;

use crate::storage::replay::Pos;
use crate::storage::structure_blocks::{Tally, within};

/// The block of each chest minecart, and its loot.
type Carts = BTreeSet<([i32; 3], String, i64)>;

/// Whether vanilla spawned a chest minecart in the chunk.
pub fn has_cart(recorded: &mut Regions, chunk: Pos) -> bool {
    !recorded_carts(recorded, chunk).is_empty()
}

fn recorded_carts(recorded: &mut Regions, (x, z): Pos) -> Carts {
    recorded
        .read_nbt(x, z)
        .unwrap()
        .map(|nbt| EntityChunk::decode(&nbt, "recorded entities").unwrap())
        .into_iter()
        .flat_map(|chunk| chunk.entities)
        .filter_map(|e| recorded_cart(&e))
        .collect()
}

/// Compares the chest minecarts of `boxes` that lie in the chunk with those that vanilla
/// spawned there. Vanilla's settle onto their rail, so their block is compared.
pub fn compare_carts(
    world: &FeatureWorld,
    recorded: &mut Regions,
    (x, z): Pos,
    boxes: &[BBox],
    tally: &mut Tally,
) {
    let inside = |at: [i32; 3]| boxes.iter().any(|b| within(b, at));
    let data = world.region().chunk((x, z)).unwrap();
    let mine: Carts = data
        .entities()
        .iter()
        .filter_map(|entity| match *entity {
            StructureEntity::ChestCart {
                at,
                loot_table,
                seed,
            } if inside(at) => Some((at, loot_table.to_owned(), seed)),
            _ => None,
        })
        .collect();
    let theirs: Carts = recorded_carts(recorded, (x, z))
        .into_iter()
        .filter(|(at, ..)| inside(*at))
        .collect();
    tally.entities += theirs.len();
    tally.carts += theirs.len();
    if mine != theirs {
        let line = format!("carts of {x} {z}: mine {mine:?} want {theirs:?}");
        tally.wrong_entities.push(line);
    }
}

fn recorded_cart(entity: &Entity) -> Option<([i32; 3], String, i64)> {
    if entity.id.as_deref() != Some("minecraft:chest_minecart") {
        return None;
    }
    let [x, y, z] = entity.base.pos?;
    let at = block_of([x, y, z]);
    match (
        entity.extra.get("LootTable"),
        entity.extra.get("LootTableSeed"),
    ) {
        (Some(Nbt::String(table)), Some(Nbt::Long(seed))) => Some((at, table.clone(), *seed)),
        _ => panic!("a recorded chest minecart without loot: {entity:?}"),
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
fn block_of(at: [f64; 3]) -> [i32; 3] {
    at.map(|v| v.floor() as i32)
}
