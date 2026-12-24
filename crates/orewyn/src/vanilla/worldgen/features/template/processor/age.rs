//! `BlockAgeProcessor` and `BlackstoneReplaceProcessor`, which ruined portals use.

use crate::vanilla::worldgen::features::region::Shared;
use crate::vanilla::worldgen::features::registry::{State, StateRegistry};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// The properties that stairs, slabs and walls can share with their replacement.
const SHAPE_PROPERTIES: [&str; 10] = [
    "facing",
    "half",
    "shape",
    "waterlogged",
    "type",
    "up",
    "north",
    "east",
    "south",
    "west",
];

/// `withPropertiesOf`: the default state of `name` with the properties of `from`.
fn like(registry: &StateRegistry, name: &str, from: State) -> State {
    let mut state = registry.default_state(name).unwrap_or(from);
    for property in SHAPE_PROPERTIES {
        if let Some(value) = registry.get(from, property) {
            state = registry.with(state, property, value);
        }
    }
    state
}

/// Stairs of `name` with a random facing and half.
fn random_stairs(registry: &StateRegistry, name: &str, random: &mut LegacyRandom) -> State {
    let state = registry.default_state(name).unwrap_or_default();
    let facing = ["north", "east", "south", "west"][java::index(random.next_int_bounded(4))];
    let half = ["top", "bottom"][java::index(random.next_int_bounded(2))];
    registry.with(registry.with(state, "facing", facing), "half", half)
}

fn either(
    mossiness: f32,
    plain: [State; 2],
    mossy: [State; 2],
    random: &mut LegacyRandom,
) -> State {
    let from = if random.next_float() < mossiness {
        mossy
    } else {
        plain
    };
    from[java::index(random.next_int_bounded(2))]
}

/// The block as `block_age` leaves it.
pub(super) fn aged(
    shared: &Shared,
    state: State,
    mossiness: f32,
    random: &mut LegacyRandom,
) -> State {
    let registry = &shared.registry;
    let name = registry.name(state);
    let block = |name: &str| registry.default_state(name).unwrap_or(state);
    let tagged = |tag: &str| shared.blocks.contains(tag, name);
    if matches!(
        name,
        "minecraft:stone_bricks" | "minecraft:stone" | "minecraft:chiseled_stone_bricks"
    ) {
        if random.next_float() >= 0.5 {
            return state;
        }
        // Vanilla makes both choices, drawing for both stairs, before it picks one.
        let plain = [
            block("minecraft:cracked_stone_bricks"),
            random_stairs(registry, "minecraft:stone_brick_stairs", random),
        ];
        let mossy = [
            block("minecraft:mossy_stone_bricks"),
            random_stairs(registry, "minecraft:mossy_stone_brick_stairs", random),
        ];
        return either(mossiness, plain, mossy, random);
    }
    if tagged("minecraft:stairs") {
        if random.next_float() >= 0.5 {
            return state;
        }
        let mossy = [
            like(registry, "minecraft:mossy_stone_brick_stairs", state),
            block("minecraft:mossy_stone_brick_slab"),
        ];
        let plain = [
            block("minecraft:stone_slab"),
            block("minecraft:stone_brick_slab"),
        ];
        return either(mossiness, plain, mossy, random);
    }
    let mossy_of = if tagged("minecraft:slabs") {
        Some("minecraft:mossy_stone_brick_slab")
    } else if tagged("minecraft:walls") {
        Some("minecraft:mossy_stone_brick_wall")
    } else {
        None
    };
    if let Some(mossy) = mossy_of {
        return if random.next_float() < mossiness {
            like(registry, mossy, state)
        } else {
            state
        };
    }
    if name == "minecraft:obsidian" && random.next_float() < 0.15 {
        return block("minecraft:crying_obsidian");
    }
    state
}

/// The blackstone counterpart of a stone block.
pub(super) fn blackstone(registry: &StateRegistry, state: State) -> State {
    let Some(name) = registry.name(state).strip_prefix("minecraft:") else {
        return state;
    };
    let new = match name {
        "cobblestone" | "mossy_cobblestone" => "blackstone",
        "stone" => "polished_blackstone",
        "stone_bricks" | "mossy_stone_bricks" => "polished_blackstone_bricks",
        "cobblestone_stairs" | "mossy_cobblestone_stairs" => "blackstone_stairs",
        "stone_stairs" => "polished_blackstone_stairs",
        "stone_brick_stairs" | "mossy_stone_brick_stairs" => "polished_blackstone_brick_stairs",
        "cobblestone_slab" | "mossy_cobblestone_slab" => "blackstone_slab",
        "smooth_stone_slab" | "stone_slab" => "polished_blackstone_slab",
        "stone_brick_slab" | "mossy_stone_brick_slab" => "polished_blackstone_brick_slab",
        "stone_brick_wall" | "mossy_stone_brick_wall" => "polished_blackstone_brick_wall",
        "cobblestone_wall" | "mossy_cobblestone_wall" => "blackstone_wall",
        "chiseled_stone_bricks" => "chiseled_polished_blackstone",
        "cracked_stone_bricks" => "cracked_polished_blackstone_bricks",
        "iron_bars" => "iron_chain",
        _ => return state,
    };
    let mut out = registry
        .default_state(&format!("minecraft:{new}"))
        .unwrap_or(state);
    for property in ["facing", "half", "type"] {
        if let Some(value) = registry.get(state, property) {
            out = registry.with(out, property, value);
        }
    }
    out
}
