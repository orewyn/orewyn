//! The fixed facts of blocks and items (`host:registry/read`): tags, properties, right tools and
//! changing one property of a state. Needs the permission `host:registry/read`.
//!
//! No answer changes while the instance runs, so a plugin may keep one.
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

/// The properties of a block state.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts of a block, as vanilla has them"
)]
pub struct BlockProperties {
    /// Whether it blocks movement, as vanilla's `blocksMotion`.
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
    /// How long it takes to mine; -1 for a block that cannot be broken.
    pub hardness: f32,
    /// The light it gives, 0 to 15.
    pub light_emission: u8,
    /// The light it takes away, 0 to 15.
    pub light_opacity: u8,
}

/// What an item gives when eaten.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Food {
    /// The hunger points it restores.
    pub nutrition: u32,
    /// The saturation it restores.
    pub saturation: f32,
    /// Whether a player who is not hungry can eat it.
    pub always_eat: bool,
}

/// The properties of an item.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemProperties {
    /// The most in one stack.
    pub max_stack: u8,
    /// The durability; 0 for an item that takes no damage.
    pub max_damage: u32,
    /// What it gives when eaten, for food.
    pub food: Option<Food>,
}

#[cfg(orewyn_worlds)]
mod calls;
