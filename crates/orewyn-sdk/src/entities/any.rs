//! Any entity, a player or not, whoever spawned it, named by its UUID
//! (`host:entities/any`).

use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::entities::StandSlot;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::items::{Item, pack};
use crate::world::host::entities::any;
use crate::{Rotation, Vec3};

impl Ctx {
    /// Puts the entity with `uuid` at a position and `[yaw, pitch]` of a world, at the end of
    /// the tick. The UUID can be the [`Entity::uuid`](crate::cmd::Entity::uuid)
    /// that a selector names. This and the other `*_any` methods need `host:entities/any`, and do
    /// nothing when no entity has the UUID by then.
    ///
    /// ```
    /// use orewyn::cmd::Entity;
    /// use orewyn::prelude::*;
    ///
    /// fn launch(ctx: &mut Ctx, targets: &[Entity]) -> Result<(), Error> {
    ///     for target in targets {
    ///         ctx.push_any(&target.uuid, [0.0, 1.0, 0.0])?;
    ///     }
    ///     Ok(())
    /// }
    /// # let _ = launch;
    /// ```
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID, the handle is stale or a value is not finite.
    pub fn teleport_any(
        &mut self,
        uuid: &str,
        world: WorldHandle,
        at: impl Into<Vec3>,
        rotation: impl Into<Rotation>,
    ) -> Result<(), Error> {
        let Vec3 { x, y, z } = at.into();
        let Rotation { yaw, pitch } = rotation.into();
        Ok(any::teleport(uuid, world.to_wit(), x, y, z, yaw, pitch)?)
    }

    /// Turns it to `[yaw, pitch]` where it is.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or an angle is not finite.
    pub fn turn_any(&mut self, uuid: &str, rotation: impl Into<Rotation>) -> Result<(), Error> {
        let Rotation { yaw, pitch } = rotation.into();
        Ok(any::turn(uuid, yaw, pitch)?)
    }

    /// Takes it away without drops. A player stays.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID.
    pub fn remove_any(&mut self, uuid: &str) -> Result<(), Error> {
        Ok(any::remove(uuid)?)
    }

    /// Kills a player or a mob, which drops what it has. Removes anything else.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID.
    pub fn kill_any(&mut self, uuid: &str) -> Result<(), Error> {
        Ok(any::kill(uuid)?)
    }

    /// Hurts a player or a mob, as [`Self::damage_player`] does a player.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or the amount is not above 0 and at most 1024.
    pub fn damage_any(&mut self, uuid: &str, kind: &str, amount: f32) -> Result<(), Error> {
        Ok(any::damage(uuid, kind, amount)?)
    }

    /// Hurts it as [`Self::damage_any`], from a point, which a hit that knocks back pushes
    /// it away from, as `damage ... at` does.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID, a value is not finite or the amount is not above 0 and at
    /// most 1024.
    pub fn damage_any_at(
        &mut self,
        uuid: &str,
        kind: &str,
        amount: f32,
        at: impl Into<Vec3>,
    ) -> Result<(), Error> {
        let Vec3 { x, y, z } = at.into();
        Ok(any::damage_at(uuid, kind, amount, x, y, z)?)
    }

    /// Hurts it as [`Self::damage_any`], by the entity `by`. The knockback pushes it
    /// away from `by`, and the death message names `by`. `cause` is who is behind `by`, such as
    /// the shooter of an arrow. The message and the kill are then theirs. Nothing happens
    /// when nobody has one of them.
    ///
    /// # Errors
    ///
    /// When a UUID is no UUID or the amount is not above 0 and at most 1024.
    pub fn damage_any_by(
        &mut self,
        uuid: &str,
        kind: &str,
        amount: f32,
        by: &str,
        cause: Option<&str>,
    ) -> Result<(), Error> {
        let cause = cause.unwrap_or(by);
        Ok(any::damage_by(uuid, kind, amount, by, cause)?)
    }

    /// Gives it a velocity of `[x, y, z]` blocks per tick, each from -3.9 to 3.9.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or a value is out of range.
    pub fn push_any(&mut self, uuid: &str, at: impl Into<Vec3>) -> Result<(), Error> {
        let Vec3 { x, y, z } = at.into();
        Ok(any::push(uuid, x, y, z)?)
    }

    /// Gives a player or a mob a status effect, as [`Self::add_effect`] does.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID, there is no such effect or the duration is 0.
    pub fn add_effect_any(
        &mut self,
        uuid: &str,
        effect: &str,
        amplifier: u8,
        duration: i32,
        particles: bool,
    ) -> Result<(), Error> {
        let amplifier = u32::from(amplifier);
        Ok(any::add_effect(
            uuid, effect, amplifier, duration, particles,
        )?)
    }

    /// Takes a status effect away from a player or a mob.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or there is no such effect.
    pub fn remove_effect_any(&mut self, uuid: &str, effect: &str) -> Result<(), Error> {
        Ok(any::remove_effect(uuid, effect)?)
    }

    /// Takes every status effect away from a player or a mob.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID.
    pub fn clear_effects_any(&mut self, uuid: &str) -> Result<(), Error> {
        Ok(any::clear_effects(uuid)?)
    }

    /// Sets the base value of an attribute, as [`Self::set_attribute`] does, until it is
    /// reset or the entity unloads. A mob heeds `max_health`, `jump_strength` and
    /// `step_height`.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID, the attribute is none that can be set or the value is out
    /// of its range.
    pub fn set_attribute_any(&mut self, uuid: &str, name: &str, value: f64) -> Result<(), Error> {
        Ok(any::set_attribute(uuid, name, value)?)
    }

    /// Gives an attribute its vanilla base value again.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or the attribute is none that can be set.
    pub fn reset_attribute_any(&mut self, uuid: &str, name: &str) -> Result<(), Error> {
        Ok(any::reset_attribute(uuid, name)?)
    }

    /// Sets what a player or a mob holds and wears. A slot without an entry keeps what it
    /// has, and `None` empties a slot.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or an item does not read.
    pub fn equip_any(
        &mut self,
        uuid: &str,
        slots: &[(StandSlot, Option<Item>)],
    ) -> Result<(), Error> {
        let mut items = Vec::new();
        for (slot, item) in slots {
            pack(&mut items, *slot as u8, item.as_ref())?;
        }
        Ok(any::equip(uuid, &items)?)
    }
}
