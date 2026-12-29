//! Any entity, a player or not, whoever spawned it, named by its UUID
//! (`host:entities/any`).

use super::placed::pack_slots;
use crate::Uuid;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::events::Hand;
use crate::items::{EquipmentSlot, Item};
use crate::world::host::entities::any;
use crate::{Rotation, Vec3};
use alloc::string::ToString;

/// How an arm moves in a swing, as the animations of `/swing`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwingAnimation {
    /// The arm does not move.
    None,
    /// The swing of a hit, which `/swing` uses when it names none.
    Whack,
    /// The thrust of a spear.
    Stab,
}

impl SwingAnimation {
    fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Whack => "whack",
            Self::Stab => "stab",
        }
    }
}

impl Ctx {
    /// Puts the entity with `uuid` at a position and rotation of a world, at the end of
    /// the tick. The UUID can be the [`Entity::uuid`](crate::cmd::Entity::uuid)
    /// that a selector names. This and the other `*_any` methods need `host:entities/any`, and do
    /// nothing when no entity has the UUID by then. A minecart, boat or placed entity stays in
    /// its world.
    ///
    /// ```
    /// use orewyn::cmd::Entity;
    /// use orewyn::prelude::*;
    ///
    /// fn launch(ctx: &mut Ctx, targets: &[Entity]) -> Result<(), Error> {
    ///     for target in targets {
    ///         ctx.push_any(target.uuid, [0.0, 1.0, 0.0])?;
    ///     }
    ///     Ok(())
    /// }
    /// # let _ = launch;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale or a value is not finite.
    pub fn teleport_any(
        &mut self,
        uuid: Uuid,
        world: WorldHandle,
        at: impl Into<Vec3>,
        rotation: impl Into<Rotation>,
    ) -> Result<(), Error> {
        let Vec3 { x, y, z } = at.into();
        let Rotation { yaw, pitch } = rotation.into();
        Ok(any::teleport(
            &uuid.to_string(),
            world.to_wit(),
            x,
            y,
            z,
            yaw,
            pitch,
        )?)
    }

    /// Swings the arm of a player or a living entity, an armour stand too, at the end of
    /// the tick, as `/swing` does. `duration` is in ticks, at least 1; an item that names
    /// no swing takes 6. Those who see the entity get the swing, and so does a player of
    /// their own.
    ///
    /// ```
    /// use orewyn::cmd::Entity;
    /// use orewyn::prelude::*;
    ///
    /// fn wave(ctx: &mut Ctx, targets: &[Entity]) -> Result<(), Error> {
    ///     for target in targets {
    ///         ctx.swing_any(target.uuid, Hand::Main, SwingAnimation::Whack, 6)?;
    ///     }
    ///     Ok(())
    /// }
    /// # let _ = wave;
    /// ```
    ///
    /// # Errors
    ///
    /// When `duration` is 0 or above `i32::MAX`.
    pub fn swing_any(
        &mut self,
        uuid: Uuid,
        hand: Hand,
        animation: SwingAnimation,
        duration: u32,
    ) -> Result<(), Error> {
        let off_hand = hand == Hand::Off;
        let uuid = uuid.to_string();
        Ok(any::swing(&uuid, off_hand, animation.name(), duration)?)
    }

    /// Turns it to `rotation` where it is.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or an angle is not finite.
    pub fn turn_any(&mut self, uuid: Uuid, rotation: impl Into<Rotation>) -> Result<(), Error> {
        let Rotation { yaw, pitch } = rotation.into();
        Ok(any::turn(&uuid.to_string(), yaw, pitch)?)
    }

    /// Takes it away without drops. A player stays.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID.
    pub fn remove_any(&mut self, uuid: Uuid) -> Result<(), Error> {
        Ok(any::remove(&uuid.to_string())?)
    }

    /// Kills a player or a mob, which drops what it has. Removes anything else.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID.
    pub fn kill_any(&mut self, uuid: Uuid) -> Result<(), Error> {
        Ok(any::kill(&uuid.to_string())?)
    }

    /// Hurts a player or a mob, as [`Self::damage_player`] does a player.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or the amount is not above 0 and at most 1024.
    pub fn damage_any(&mut self, uuid: Uuid, kind: &str, amount: f32) -> Result<(), Error> {
        Ok(any::damage(&uuid.to_string(), kind, amount)?)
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
        uuid: Uuid,
        kind: &str,
        amount: f32,
        at: impl Into<Vec3>,
    ) -> Result<(), Error> {
        let Vec3 { x, y, z } = at.into();
        Ok(any::damage_at(&uuid.to_string(), kind, amount, x, y, z)?)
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
        uuid: Uuid,
        kind: &str,
        amount: f32,
        by: Uuid,
        cause: Option<Uuid>,
    ) -> Result<(), Error> {
        let (by, cause) = (by.to_string(), cause.unwrap_or(by).to_string());
        Ok(any::damage_by(
            &uuid.to_string(),
            kind,
            amount,
            &by,
            &cause,
        )?)
    }

    /// Gives it a velocity in blocks per tick, each part from -3.9 to 3.9.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or a value is out of range.
    pub fn push_any(&mut self, uuid: Uuid, at: impl Into<Vec3>) -> Result<(), Error> {
        let Vec3 { x, y, z } = at.into();
        Ok(any::push(&uuid.to_string(), x, y, z)?)
    }

    /// Gives a player or a mob a status effect, as [`Self::add_effect`] does.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID, there is no such effect or the duration is 0.
    pub fn add_effect_any(
        &mut self,
        uuid: Uuid,
        effect: &str,
        amplifier: u8,
        duration: i32,
        particles: bool,
    ) -> Result<(), Error> {
        let amplifier = u32::from(amplifier);
        Ok(any::add_effect(
            &uuid.to_string(),
            effect,
            amplifier,
            duration,
            particles,
        )?)
    }

    /// Takes a status effect away from a player or a mob.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or there is no such effect.
    pub fn remove_effect_any(&mut self, uuid: Uuid, effect: &str) -> Result<(), Error> {
        Ok(any::remove_effect(&uuid.to_string(), effect)?)
    }

    /// Takes every status effect away from a player or a mob.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID.
    pub fn clear_effects_any(&mut self, uuid: Uuid) -> Result<(), Error> {
        Ok(any::clear_effects(&uuid.to_string())?)
    }

    /// Sets the base value of an attribute, as [`Self::set_attribute`] does, until it is
    /// reset. It is saved with the entity. A mob heeds `max_health`, `movement_speed`,
    /// `jump_strength`, `step_height`, `gravity`, `safe_fall_distance` and
    /// `fall_damage_multiplier`.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID, the game has no such attribute or the value is out
    /// of its range.
    pub fn set_attribute_any(&mut self, uuid: Uuid, name: &str, value: f64) -> Result<(), Error> {
        Ok(any::set_attribute(&uuid.to_string(), name, value)?)
    }

    /// Gives an attribute its vanilla base value again.
    ///
    /// # Errors
    ///
    /// When the game has no such attribute.
    pub fn reset_attribute_any(&mut self, uuid: Uuid, name: &str) -> Result<(), Error> {
        Ok(any::reset_attribute(&uuid.to_string(), name)?)
    }

    /// Sets what a player or a mob holds and wears. A slot without an entry keeps what it
    /// has, and `None` empties a slot.
    ///
    /// # Errors
    ///
    /// When `uuid` is no UUID or an item does not read.
    pub fn equip_any(
        &mut self,
        uuid: Uuid,
        slots: &[(EquipmentSlot, Option<Item>)],
    ) -> Result<(), Error> {
        Ok(any::equip(&uuid.to_string(), &pack_slots(slots)?)?)
    }
}
