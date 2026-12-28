//! Where the eyes of any player or entity are, named by its UUID (`host:entities/any`).

use alloc::string::ToString;

use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::world::host::entities::any;

impl Ctx {
    /// How high above its feet the eyes of a player or an entity are, from the last tick.
    /// Add it to the position to aim at the eyes, as vanilla's `eyes` anchor does. A
    /// sneaking, swimming, gliding or sleeping player has lower eyes than a standing one.
    ///
    /// ```
    /// use orewyn::cmd::Entity;
    /// use orewyn::prelude::*;
    ///
    /// fn eyes_of(ctx: &Ctx, target: &Entity) -> Result<Vec3, Error> {
    ///     let up = ctx.eye_height_any(target.uuid.parse()?)?.unwrap_or(0.0);
    ///     let Vec3 { x, y, z } = target.position;
    ///     Ok(Vec3 { x, y: y + f64::from(up), z })
    /// }
    /// # let _ = eyes_of;
    /// ```
    ///
    /// The answer is `None` when nobody has the UUID. It is also `None` for an entity that
    /// no tick runs, such as a placed item frame. So is a type of unknown size, such as a
    /// painting.
    ///
    /// # Errors
    ///
    /// When the call fails.
    pub fn eye_height_any(&self, uuid: Uuid) -> Result<Option<f32>, Error> {
        Ok(any::eye_height(&uuid.to_string())?)
    }
}
