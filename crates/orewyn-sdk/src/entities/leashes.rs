//! The leashes of any mob or boat (`host:entities/any`, and `host:entities/read` to read them).
//! A player's click ties and takes off leashes without a plugin. These calls are for what else
//! a plugin makes of a leash.

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::entities::{any, read};
use crate::{Uuid, Vec3};
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use orewyn_shared::world::{LeashEndRow, LeashRow, db};

/// One end of a leash, as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub struct LeashEnd {
    /// Its UUID, which names it in the `*_any` methods.
    pub uuid: Uuid,
    /// Its type, without `minecraft:`, such as `player`, `cow`, `oak_boat` or `leash_knot`.
    pub kind: String,
    /// Its feet.
    pub position: Vec3,
    /// In blocks per tick. Zero for a player, whose client moves them.
    pub velocity: Vec3,
    /// In degrees.
    pub yaw: f32,
    /// How wide its box is.
    pub width: f32,
    /// How tall its box is.
    pub height: f32,
}

/// One leash, as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub struct Leash {
    /// The mob or boat that hangs on it.
    pub held: LeashEnd,
    /// Who holds it: a player, a mob, a boat or a knot on a fence.
    pub holder: LeashEnd,
}

impl From<LeashEndRow> for LeashEnd {
    fn from(row: LeashEndRow) -> Self {
        Self {
            uuid: Uuid(row.uuid),
            kind: row.kind,
            position: row.position,
            velocity: row.velocity,
            yaw: row.yaw,
            width: row.width,
            height: row.height,
        }
    }
}

impl Ctx {
    /// The leashes whose mob or boat is within `radius` blocks of `center`, nearest first, as
    /// the last tick left them, whoever tied them. Needs `host:entities/read`.
    ///
    /// ```
    /// use orewyn::Uuid;
    /// use orewyn::prelude::*;
    ///
    /// fn led_by(ctx: &Ctx, world: WorldHandle, at: Vec3, player: Uuid) -> Result<usize, Error> {
    ///     let near = ctx.leashes_near(world, at, 16.0)?;
    ///     Ok(near.iter().filter(|l| l.holder.uuid == player).count())
    /// }
    /// # let _ = led_by;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, a value is not finite or the permission is missing.
    pub fn leashes_near(
        &self,
        world: WorldHandle,
        center: impl Into<Vec3>,
        radius: f64,
    ) -> Result<Vec<Leash>, Error> {
        let Vec3 { x, y, z } = center.into();
        let bytes = read::leashes(world.to_wit(), x, y, z, radius)?;
        let rows: Vec<LeashRow> = db::decode(&bytes)
            .ok_or_else(|| Error::new("the instance sent a list that does not read"))?;
        let leash = |row: LeashRow| Leash {
            held: row.held.into(),
            holder: row.holder.into(),
        };
        Ok(rows.into_iter().map(leash).collect())
    }

    /// Gives the leash of the mob or boat `uuid` its own lengths while `holder` holds it. It
    /// breaks beyond `snap` blocks, at most 64, and pulls beyond `elastic`.
    ///
    /// Without `elastic` it never pulls, and [`Self::push_any`] can pull in its place. A leash
    /// has 12 and 6 blocks otherwise. The lengths are not saved. They apply at the end of the
    /// tick, so give them before [`Self::set_leash_any`] ties what is further away.
    ///
    /// # Errors
    ///
    /// When a UUID is no UUID or a length is out of range.
    pub fn set_leash_lengths_any(
        &mut self,
        uuid: Uuid,
        holder: Uuid,
        snap: f32,
        elastic: Option<f32>,
    ) -> Result<(), Error> {
        let (uuid, holder) = (uuid.to_string(), holder.to_string());
        let elastic = elastic.unwrap_or(0.0);
        Ok(any::set_leash_lengths(&uuid, &holder, snap, elastic)?)
    }

    /// Ties the leash of the mob or boat `uuid` to `holder`, a player, mob or boat within 12
    /// blocks, in place of whoever held it. No lead is spent or dropped. It needs
    /// `host:entities/any`, and applies at the end of the tick.
    ///
    /// With `by`, it happens in the name of that player: the plugins can refuse it as
    /// `orewyn:player/leash-entity`, and `holder` cannot be another player.
    ///
    /// ```
    /// use orewyn::Uuid;
    /// use orewyn::prelude::*;
    ///
    /// fn pass_on(ctx: &mut Ctx, led: Uuid, to: Uuid, player: Uuid) -> Result<(), Error> {
    ///     ctx.set_leash_any(led, to, Some(player))
    /// }
    /// # let _ = pass_on;
    /// ```
    ///
    /// # Errors
    ///
    /// When a UUID is no UUID.
    pub fn set_leash_any(
        &mut self,
        uuid: Uuid,
        holder: Uuid,
        by: Option<Uuid>,
    ) -> Result<(), Error> {
        let (uuid, holder) = (uuid.to_string(), holder.to_string());
        Ok(any::leash(&uuid, &holder, &name(by))?)
    }

    /// Takes the leash off the mob or boat `uuid`, without a drop. `by` is as for
    /// [`Self::set_leash_any`], with `orewyn:player/unleash-entity`.
    ///
    /// # Errors
    ///
    /// When a UUID is no UUID.
    pub fn remove_leash_any(&mut self, uuid: Uuid, by: Option<Uuid>) -> Result<(), Error> {
        Ok(any::unleash(&uuid.to_string(), &name(by))?)
    }
}

fn name(player: Option<Uuid>) -> String {
    player.map_or_else(String::new, |p| p.to_string())
}
