//! The area effect clouds of a world: those of lingering potions and of dragon fireballs.

use alloc::string::ToString;
use alloc::vec::Vec;

use orewyn_shared::world::CloudRow;

use super::loose::rows;
use crate::Uuid;
use crate::Vec3;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::entities::{read, write};

/// One area effect cloud, as the last tick left it. It names the cloud in the call that
/// sets its radius.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectCloud {
    /// Its UUID.
    pub uuid: Uuid,
    /// Its centre, at the bottom.
    pub position: Vec3,
    /// In blocks.
    pub radius: f32,
    /// The ticks until it ends by age, and none for one that never does. A cloud that
    /// shrinks can end sooner.
    pub ticks_left: Option<u32>,
    /// Whether it is the breath of a dragon and not a potion.
    pub dragon_breath: bool,
}

impl Ctx {
    /// The area effect clouds within `radius` blocks of `center`, nearest first, as the
    /// last tick left them. Needs `host:entities/read`.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn clear(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ///     for cloud in ctx.effect_clouds(world, [0.5, 64.0, 0.5], 8.0)? {
    ///         if cloud.dragon_breath {
    ///             ctx.set_cloud_radius(world, &cloud, cloud.radius - 0.5)?;
    ///         }
    ///     }
    ///     Ok(())
    /// }
    /// # let _ = clear;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, a value is not finite or the permission is missing.
    pub fn effect_clouds(
        &self,
        world: WorldHandle,
        center: impl Into<Vec3>,
        radius: f64,
    ) -> Result<Vec<EffectCloud>, Error> {
        let Vec3 { x, y, z } = center.into();
        let bytes = read::clouds(world.to_wit(), x, y, z, radius)?;
        let rows: Vec<CloudRow> = rows(&bytes)?;
        let cloud = |row: CloudRow| EffectCloud {
            uuid: Uuid(row.uuid),
            position: row.position,
            radius: row.radius,
            ticks_left: row.ticks_left,
            dragon_breath: row.dragon_breath,
        };
        Ok(rows.into_iter().map(cloud).collect())
    }

    /// Sets the radius of a cloud at the end of the tick, from 0 to 32 blocks. A radius
    /// below 0.5 takes the cloud away, so 0 always does. Needs `host:entities/write`.
    ///
    /// # Errors
    ///
    /// When the handle is stale, the radius is out of range, the permission is missing or
    /// the plugin asked for too much in this tick.
    pub fn set_cloud_radius(
        &mut self,
        world: WorldHandle,
        cloud: &EffectCloud,
        radius: f32,
    ) -> Result<(), Error> {
        let id = cloud.uuid.to_string();
        Ok(write::set_cloud_radius(world.to_wit(), &id, radius)?)
    }
}
