//! Reading blocks, biomes, heights, light and block entities (`host:blocks/read`), and setting
//! blocks (`host:blocks/write`).
//!
//! A read never loads a chunk: a position in a chunk that is neither loaded nor fetched gives
//! `None`. States are typed by name, such as `"minecraft:stone"` or
//! `"minecraft:oak_log[axis=y]"`.
//!
//! A build larger than one tick takes, or a shape, goes through
//! [`Ctx::build`](crate::Ctx) or [`Ctx::fill`](crate::Ctx), which write it over several ticks.
//! The entities of a [schematic](crate::schematic) follow with
//! [`Ctx::restore_entities`](crate::Ctx).
//!
//! To read chunks that no player holds, ask for them with [`Ctx::fetch_chunks`](crate::Ctx).
//! The answer arrives in the next tick at `#[orewyn::fetched]`, and the reads see the chunks
//! during that tick only. A fetch never generates a chunk and never changes the world.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn ask(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
//!     ctx.fetch_chunks(world, &[[0, 0], [1, 0]])?;
//!     Ok(())
//! }
//!
//! fn answered(ctx: &mut Ctx, world: WorldHandle, reply: &Answer<Vec<bool>>) -> Result<(), Error> {
//!     if let Ok(stored) = &reply.result
//!         && stored.first() == Some(&true)
//!     {
//!         let block = ctx.block(world, [0, 60, 0])?;
//!         ctx.info(format!("fetch {}: {block:?}", reply.ticket.0));
//!     }
//!     Ok(())
//! }
//! # let _ = (ask, answered);
//! ```
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn is_stone(ctx: &mut Ctx, world: WorldHandle) -> Result<bool, Error> {
//!     let stone = ctx.block_state("minecraft:stone")?;
//!     Ok(ctx.block(world, [0, 60, 0])? == Some(stone))
//! }
//! # let _ = is_stone;
//! ```

#[cfg(orewyn_blocks)]
mod asks;
#[cfg(orewyn_blocks)]
mod cause;
mod fetch;
mod ticks;
pub use ticks::ScheduledTick;
mod biomes;
#[cfg(orewyn_blocks)]
pub mod level;
#[cfg(orewyn_blocks)]
mod minecart;
#[cfg(orewyn_blocks)]
pub use minecart::{Minecart, MinecartFacts};
#[cfg(orewyn_blocks)]
mod moving;
mod nearest;
#[cfg(orewyn_blocks)]
mod ordered;
#[cfg(orewyn_blocks)]
mod pressing;
#[cfg(orewyn_blocks)]
mod spawning;
#[cfg(orewyn_worlds)]
mod station;
#[cfg(orewyn_blocks)]
mod strike;
#[cfg(orewyn_blocks)]
mod updates;
use crate::Vec3;
pub(crate) use biomes::{BIOMES, biomes};
#[cfg(orewyn_blocks)]
pub use cause::Cause;
#[cfg(orewyn_worlds)]
pub use causes::Explosion;
pub(crate) use claims::{CLAIMS, claimed};
pub use fetch::{BlockEntity, Light};
pub(crate) use fetch::{POINTS, SENDER, points, reply};
pub(crate) use grown::{GROWN, grown};
#[cfg(orewyn_blocks)]
pub use level::Level;
#[cfg(orewyn_blocks)]
pub use moving::{Moving, Side};
pub use nearest::Nearest;
pub(crate) use nearest::{NEAREST, nearest};
#[cfg(orewyn_blocks)]
pub use ordered::{React, Reaction};
#[cfg(orewyn_blocks)]
pub use pressing::Pressing;
#[cfg(orewyn_worlds)]
pub use station::{
    Beacon, Brewed, Charted, ContainerFill, EnchantOffer, Forged, Forging, Gift, Ground, Nearby,
    Smelted,
};
#[cfg(orewyn_blocks)]
pub use strike::{Strike, StrikeOutcome};

/// What the sky drops on a column of a weather tick.
// closed: the sky drops rain, snow or nothing
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Falls {
    /// Nothing: it is dry, or the biome has neither rain nor snow.
    Nothing,
    /// Rain.
    Rain,
    /// Snow.
    Snow,
}

/// A right click on a claimed block, for `#[orewyn::use_block]`.
#[cfg(orewyn_blocks)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockUse {
    /// Who clicked.
    pub player: crate::handles::PlayerHandle,
    /// The side: down, up, north, south, west, east.
    pub face: u8,
    /// Where on the block, from 0 to 1 on each axis: x, y, z.
    pub cursor: [f32; 3],
    /// The hand that clicked.
    pub hand: crate::events::Hand,
}

/// What a claimed block does to the item of a dispenser (`#[orewyn::dispensed]`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Dispense {
    /// The plugin used the item, at this cost.
    Used(ItemCost),
    /// The dispense fails: the dispenser keeps the item and does not throw it out.
    Refused,
}

/// What a use of an item on a claimed block costs it (`#[orewyn::use_block]`,
/// `#[orewyn::dispensed]`).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ItemCost {
    /// Nothing.
    Keep,
    /// One item is used up.
    UseOne,
    /// A tool loses this much durability, and breaks when it has none left.
    Damage(u32),
    /// One item turns into the item of this ID, such as `minecraft:honey_bottle`.
    Becomes(crate::__private::String),
}

/// A player who holds an item in use on a claimed block, for `#[orewyn::held_use]` and
/// `#[orewyn::held_use_ended]`. The claim is `held-use`, and `#[orewyn::hold_use]` starts it.
#[cfg(orewyn_blocks)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldUse {
    /// Who holds it.
    pub player: crate::handles::PlayerHandle,
    /// The side that the player looks at: down, up, north, south, west, east.
    pub face: u8,
    /// The hand that holds the item.
    pub hand: crate::events::Hand,
    /// The ticks since the use began.
    pub ticks: u32,
}

/// Who the host says woke a copy that asked for it with `host:blocks/write.wake`.
pub(crate) const WRITER: &str = "host:blocks/write";

/// A block state: the ID of the vanilla block report, which the Java client also uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BlockState(pub u32);

/// A biome: the ID in the biome registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct BiomeId(pub u32);

/// Which heightmap to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum HeightKind {
    /// The highest block that is not air.
    WorldSurface = 1,
    /// The highest block that blocks movement, under water.
    OceanFloor = 3,
    /// The highest block that blocks motion or holds a fluid.
    MotionBlocking = 4,
    /// Like `MotionBlocking`, without leaves.
    MotionBlockingNoLeaves = 5,
}

/// A box that tries to move, for [`Ctx::collide`](crate::Ctx::collide). [`BoxMove::player`] is a
/// standing player.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoxMove {
    /// Where its feet are.
    pub feet: Vec3,
    /// How far it wants to go.
    pub motion: Vec3,
    /// The width.
    pub width: f32,
    /// The height.
    pub height: f32,
    /// The highest step it climbs.
    pub step: f32,
    /// Whether it stands on the ground: only then it steps up without falling.
    pub on_ground: bool,
}

impl BoxMove {
    /// The move of a standing player.
    #[must_use]
    pub fn player(feet: impl Into<Vec3>, motion: impl Into<Vec3>, on_ground: bool) -> Self {
        Self {
            feet: feet.into(),
            motion: motion.into(),
            width: 0.6,
            height: 1.8,
            step: 0.6,
            on_ground,
        }
    }
}

#[cfg(orewyn_worlds)]
pub(crate) mod build;
#[cfg(orewyn_worlds)]
pub(crate) mod calls;
#[cfg(orewyn_worlds)]
mod causes;
mod claims;
#[cfg(orewyn_worlds)]
mod gateway;
mod grown;
#[cfg(orewyn_worlds)]
mod heights;
#[cfg(orewyn_worlds)]
mod place;
#[cfg(orewyn_worlds)]
mod restore;
#[cfg(orewyn_worlds)]
pub(crate) mod sections;
