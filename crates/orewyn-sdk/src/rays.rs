//! What a line meets first (`host:rays/query`): a block, a fluid, an entity or a player.
//! Needs the permission `host:rays/read` and a world-aware plugin world.
//!
//! The answer comes in the call. Blocks are those of the loaded chunks, and a ray passes a
//! chunk that is not loaded. Entities are where the last tick left them. Trace all rays in
//! one call with [`crate::Ctx::trace`]: a call takes at most [`MAX_RAYS`] rays, which cross
//! at most [`MAX_RAY_BLOCKS`] blocks together.
//!
//! A copy at region scope can hit a player of another region, whose handle it cannot use.
//!
//! ```rust,ignore
//! use orewyn::rays::{Ray, RayHit};
//!
//! let ray = Ray::new(eye, end).and_entities();
//! match ctx.trace(world, &[ray])?.pop().flatten() {
//!     Some(RayHit::Block(hit)) => ctx.info(format!("block {:?}", hit.pos)),
//!     Some(RayHit::Entity(hit)) => ctx.info(format!("a {}", hit.kind)),
//!     None => {}
//! }
//! ```

pub use orewyn_shared::world::behaviour::Side;
pub use orewyn_shared::world::rays::{
    BlockHit, Blocks, Entities, EntityHit, Fluids, MAX_RAY_BLOCKS, MAX_RAY_FILTERS, MAX_RAYS, Ray,
    RayHit, Shape,
};

use crate::handles::PlayerHandle;

/// The handle of the player that a ray hit; `None` for another entity.
#[must_use]
pub fn player_of(hit: &EntityHit) -> Option<PlayerHandle> {
    hit.player
        .map(|(slot, generation)| PlayerHandle::new(slot, generation))
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use orewyn_shared::world::db;

    use super::{Ray, RayHit};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::WorldHandle;
    use crate::world::host::rays::query;

    impl Ctx {
        /// What each ray meets first, in the order of the rays.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a point is not finite, the rays are too many or too
        /// long, the world has no physics or the permission is missing.
        pub fn trace(
            &mut self,
            world: WorldHandle,
            rays: &[Ray],
        ) -> Result<Vec<Option<RayHit>>, Error> {
            let bytes = db::encode(&Vec::from(rays));
            let hits = query::trace(world.to_wit(), &bytes)?;
            db::decode(&hits).ok_or_else(|| {
                Error::from(alloc::string::String::from("the host answered no hits"))
            })
        }
    }
}
