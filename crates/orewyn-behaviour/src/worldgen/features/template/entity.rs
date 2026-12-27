//! The block entity of a placed template block.

use orewyn_shared::world::{Compound, Tag};

use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::registry::State;
use crate::vanilla::worldgen::random::RandomSource;

/// The block classes that are a `RandomizableContainer`: placing one draws its loot seed.
const CONTAINERS: [&str; 7] = [
    "ChestBlock",
    "BarrelBlock",
    "DispenserBlock",
    "HopperBlock",
    "ShulkerBoxBlock",
    "CrafterBlock",
    "DecoratedPotBlock",
];

/// Writes the data of a placed block's entity. A container draws its loot seed first.
pub(super) fn write(ctx: &mut Ctx, [x, y, z]: [i32; 3], state: State, nbt: &Compound) {
    let registry = &ctx.region.shared.registry;
    let container = CONTAINERS
        .iter()
        .any(|class| registry.is_class(state, class));
    let seed = container.then(|| ctx.random.next_long());
    if !ctx.region.load_block_entity(x, y, z, nbt) {
        return;
    }
    // The number is drawn for every container, but only one with a loot table keeps it.
    if let (Some(seed), Some(entity)) = (seed, ctx.region.block_entity_mut(x, y, z))
        && entity.contains_key("LootTable")
    {
        entity.insert("LootTableSeed".to_owned(), Tag::Long(seed));
    }
}
