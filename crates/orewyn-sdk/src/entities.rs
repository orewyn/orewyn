//! Entities that a plugin spawns, and the placed ones that it names by UUID
//! (`host:entities/read` and `write`), and any entity by UUID (`any`).
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn follow(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
//!     if let Some(stand) = ctx.entity(world, 1)? {
//!         let Vec3 { x, y, z } = stand.position;
//!         ctx.teleport_entity(world, 1, [x + 1.0, y, z], stand.rotation)?;
//!     }
//!     Ok(())
//! }
//! # let _ = follow;
//! ```

#[cfg(orewyn_worlds)]
pub use calls::EntityState;
#[cfg(orewyn_worlds)]
pub use choices::{Billboard, ItemContext, TextAlignment};
#[cfg(orewyn_worlds)]
pub use data::EntityData;

#[cfg(orewyn_worlds)]
mod any;
#[cfg(orewyn_worlds)]
mod choices;
#[cfg(orewyn_worlds)]
mod clouds;
#[cfg(orewyn_worlds)]
mod data;
#[cfg(orewyn_worlds)]
pub use clouds::EffectCloud;
#[cfg(orewyn_worlds)]
mod eyes;
#[cfg(orewyn_worlds)]
mod hive;
#[cfg(orewyn_worlds)]
mod leashes;
#[cfg(orewyn_worlds)]
mod loose;
#[cfg(orewyn_worlds)]
pub use loose::{LooseItem, Minecart};
#[cfg(orewyn_worlds)]
pub use shoulder::Shoulder;
#[cfg(orewyn_worlds)]
mod many;
#[cfg(orewyn_worlds)]
mod mob;
#[cfg(orewyn_worlds)]
mod near;
#[cfg(orewyn_worlds)]
pub use leashes::{Leash, LeashEnd};
#[cfg(orewyn_worlds)]
pub use near::NearMob;
#[cfg(orewyn_worlds)]
mod mounts;
#[cfg(orewyn_worlds)]
pub use mounts::Seating;
#[cfg(orewyn_worlds)]
mod placed;
#[cfg(orewyn_worlds)]
mod shoulder;
#[cfg(orewyn_worlds)]
mod spawn;
#[cfg(orewyn_worlds)]
mod swing;
#[cfg(orewyn_worlds)]
pub use swing::SwingAnimation;
#[cfg(orewyn_worlds)]
mod tags;
#[cfg(orewyn_worlds)]
pub use placed::Placed;
#[cfg(orewyn_worlds)]
mod transform;

#[cfg(orewyn_worlds)]
mod calls;
