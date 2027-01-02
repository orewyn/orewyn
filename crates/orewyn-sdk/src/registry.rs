//! The fixed facts of blocks, items and biomes (`host:registry/read`). These are properties,
//! right tools, changing one property of a state, the names and climates of biomes, and the
//! tags of the registries of [`TagRegistry`]. Needs the permission `host:registry/read`.
//!
//! No answer changes while the instance runs, so a plugin can keep one.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn turn_north(ctx: &mut Ctx) -> Result<BlockState, Error> {
//!     let stairs = ctx.block_state("minecraft:oak_stairs")?;
//!     let north = ctx.with_property(stairs, "facing", "north")?;
//!     if ctx.block_tagged("oak_stairs", "stairs")? && ctx.block_properties(north)?.solid {
//!         ctx.info("a solid stair");
//!     }
//!     Ok(north)
//! }
//! # let _ = turn_north;
//! ```

/// A registry whose tags a plugin reads with [`Ctx::registry_tag`](crate::ctx::Ctx).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TagRegistry {
    /// Blocks, such as the tag `logs`.
    Block,
    /// Items, such as the tag `beds`.
    Item,
    /// Fluids, such as the tag `water`.
    Fluid,
    /// Biomes, such as the tag `is_forest`.
    Biome,
    /// Enchantments, such as the tag `exclusive_set/damage`.
    Enchantment,
    /// Entity types, such as the tag `skeletons`.
    EntityType,
}

/// The properties of a block state.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts of a block, as vanilla has them"
)]
pub struct BlockProperties {
    /// Whether it blocks movement, as vanilla does.
    pub solid: bool,
    /// Whether its collision box is a whole block.
    pub full_cube: bool,
    /// Whether placing a block on it replaces it.
    pub replaceable: bool,
    /// Whether it is air.
    pub air: bool,
    /// Whether it holds water or lava.
    pub liquid: bool,
    /// Whether it drops nothing without the right tool.
    pub requires_tool: bool,
    /// How long it takes to mine. It is -1 for a block that cannot be broken.
    pub hardness: f32,
    /// The light it gives, 0 to 15.
    pub light_emission: u8,
    /// The light it takes away, 0 to 15.
    pub light_opacity: u8,
    /// The base colour that a map shows it in, 0 for none. A map colour byte is this times 4
    /// plus a shade.
    pub map_color: u8,
    /// The base colour of a column of water or lava that this state tops. It is that of the
    /// fluid, unless the state has a sturdy top.
    pub fluid_map_color: u8,
}

pub use orewyn_shared::world::Food;

/// The properties of an item.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemProperties {
    /// The most in one stack.
    pub max_stack: u8,
    /// The durability. It is 0 for an item that takes no damage.
    pub max_damage: u32,
    /// What it gives when eaten, for food.
    pub food: Option<Food>,
    /// How long it burns in a furnace, in ticks. It is 0 for no fuel.
    pub fuel: u32,
    /// How many brews it fuels in a brewing stand. It is 0 for no fuel of one.
    pub brewing_fuel: u16,
    /// Whether the bottle slots of a brewing stand take it.
    pub brewing_bottle: bool,
    /// Whether the ingredient slot of a brewing stand takes it.
    pub brewing_ingredient: bool,
    /// Whether a jukebox plays it.
    pub jukebox: bool,
}

/// The climate of a biome.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiomeClimate {
    /// The base temperature, before the height cools it.
    pub temperature: f32,
    /// Whether vanilla's temperature modifier is `frozen`, which leaves warm patches.
    pub frozen: bool,
    /// Whether rain or snow falls.
    pub precipitation: bool,
    /// Whether fire burns out faster.
    pub increased_fire_burnout: bool,
}

#[cfg(orewyn_worlds)]
mod calls;
