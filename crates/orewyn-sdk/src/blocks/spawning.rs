//! What a hook does to run a monster spawner: spawn mobs of the instance and count them.

use orewyn_shared::world::tag::binary;

use super::level::Level;
use crate::Vec3;
use crate::error::Error;
use crate::nbt_data::Compound;
use crate::world::host::blocks::level as host;

impl Level<'_> {
    /// Spawns a mob of the instance as a monster spawner does, if it may appear at `feet`. It
    /// gets the spawn gear of its type, despawns and is saved as other vanilla mobs are, and
    /// the provider of the world's mobs moves it. It is not your plugin's.
    ///
    /// `kind` is a vanilla type that lives, and `data` its entity NBT, such as the `entity` of
    /// the spawn data of a spawner. `light` is the lowest and highest block light and then
    /// sky light that the mob needs in place of the light rules of its type, such as the
    /// `custom_spawn_rules` of the spawn data.
    ///
    /// The answer is `false` where the rules or the light refuse the mob, where something is
    /// in its way, and for a monster on peaceful. It appears when the hook is over.
    ///
    /// # Errors
    ///
    /// Without the permission `host:entities/write`, for a type that is no mob, data over
    /// 64 KiB, more than 256 mobs in one call, and in a question of a station.
    pub fn spawn_natural(
        &mut self,
        kind: &str,
        feet: impl Into<Vec3>,
        yaw: f32,
        data: Option<&Compound>,
        light: Option<[(u8, u8); 2]>,
    ) -> Result<bool, Error> {
        let Vec3 { x, y, z } = feet.into();
        let data = data.map(binary::write).unwrap_or_default();
        let light = light.map(|[(low, high), (sky_low, sky_high)]| (low, high, sky_low, sky_high));
        let world = self.world.to_wit();
        Ok(host::spawn_natural(
            world, kind, x, y, z, yaw, &data, light,
        )?)
    }

    /// How many entities of the type `kind` reach into the box from `min` to `max`, whoever
    /// spawned them, those that this hook spawned included.
    ///
    /// # Errors
    ///
    /// Without the permission `host:entities/read`.
    pub fn count_entities(
        &mut self,
        kind: &str,
        min: impl Into<Vec3>,
        max: impl Into<Vec3>,
    ) -> Result<u32, Error> {
        let (min, max) = (min.into(), max.into());
        let (min, max) = ((min.x, min.y, min.z), (max.x, max.y, max.z));
        Ok(host::count_entities(self.world.to_wit(), kind, min, max)?)
    }
}
