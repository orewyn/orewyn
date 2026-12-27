//! Mobs with a body that the core runs.

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::entities::write;
use crate::{Rotation, Vec3};

impl Ctx {
    /// Spawns a mob with a body. Weapons, fire and potions hurt it as they hurt vanilla's
    /// mobs. It dies and drops `loot`, can be led and ridden, wears what a dispenser
    /// puts on it, and is saved with all of it. Your plugin keeps its mind
    /// ([`crate::mobs`]). Hear and change what happens with `orewyn:world/entity-damage`,
    /// `orewyn:world/entity-death` and the player events that name an entity.
    ///
    /// `kind` is a vanilla type that lives, `health` is above 0 and at most 1024, and
    /// `loot` names a loot table, or none. Fire and falls need a type that walks in a
    /// world with `physics = "vanilla:physics"`. Needs `host:entities/write`.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn brute(ctx: &mut Ctx, world: WorldHandle) -> Result<(), Error> {
    ///     let at = [0.5, 64.0, 0.5];
    ///     let loot = Some("minecraft:entities/cow");
    ///     ctx.spawn_mob(world, 1, "cow", at, [0.0, 0.0], 40.0, loot)
    /// }
    /// # let _ = brute;
    /// ```
    ///
    /// # Errors
    ///
    /// As [`Ctx::spawn_entity`], and when the type does not live or a value is out of
    /// range.
    #[expect(clippy::too_many_arguments, reason = "what a mob is made of")]
    pub fn spawn_mob(
        &mut self,
        world: WorldHandle,
        number: u32,
        kind: &str,
        position: impl Into<Vec3>,
        rotation: impl Into<Rotation>,
        health: f32,
        loot: Option<&str>,
    ) -> Result<(), Error> {
        let position: Vec3 = position.into();
        let rotation: Rotation = rotation.into();
        let Vec3 { x, y, z } = position;
        let Rotation { yaw, pitch } = rotation;
        let loot = loot.unwrap_or_default();
        Ok(write::spawn_mob(
            world.to_wit(),
            number,
            kind,
            x,
            y,
            z,
            yaw,
            pitch,
            health,
            loot,
        )?)
    }
}
