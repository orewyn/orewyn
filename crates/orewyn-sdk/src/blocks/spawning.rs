//! What a hook does to mobs: spawn and count them for a monster spawner, and put a chest on
//! one for a dispenser.

use orewyn_shared::nbt;

use super::level::Level;
use crate::BlockPos;
use crate::Vec3;
use crate::error::Error;
use crate::nbt_data::Compound;
use crate::world::host::blocks::level as host;

impl Level<'_> {
    /// Spawns a mob of the instance as a monster spawner does. It gets the spawn gear of its
    /// type. It despawns and is saved as other vanilla mobs are. The provider of the world's
    /// mobs moves it. It is not your plugin's.
    ///
    /// `kind` is a vanilla type that lives, and `data` is its entity NBT. For a spawner that
    /// is the `entity` of its spawn data. `light` is the least and most block light, and then
    /// sky light. It takes the place of the light rules of the type, as the
    /// `custom_spawn_rules` of spawn data do.
    ///
    /// The answer is `false` where the rules or the light refuse the mob. It is also `false`
    /// where something is in its way, and for a monster on peaceful. The mob appears when
    /// the hook is over.
    ///
    /// # Errors
    ///
    /// Without the permission `host:entities/write`. Also for a type that is no mob, data
    /// over 64 KiB, more than 256 mobs in one call, or a question of a station.
    pub fn spawn_natural(
        &mut self,
        kind: &str,
        feet: impl Into<Vec3>,
        yaw: f32,
        data: Option<&Compound>,
        light: Option<[(u8, u8); 2]>,
    ) -> Result<bool, Error> {
        let Vec3 { x, y, z } = feet.into();
        let data = data.map(nbt::write_unnamed).unwrap_or_default();
        let light = light.map(|[(low, high), (sky_low, sky_high)]| (low, high, sky_low, sky_high));
        let world = self.world.to_wit();
        Ok(host::spawn_natural(
            world, kind, x, y, z, yaw, &data, light,
        )?)
    }

    /// Puts a chest on the first mob in the block at `at` that takes one and has none, as a
    /// dispenser does. That is a mount whose provider of mobs gives it a chest, else a tamed
    /// donkey, mule or llama.
    ///
    /// The answer is `false` where no mob there takes it. The mob gets the chest when the
    /// hook is over. The call takes no item, so spend your own on `true`.
    ///
    /// # Errors
    ///
    /// Without the permission `host:entities/write`, or in a question of a station.
    pub fn chest_mob(&mut self, at: impl Into<BlockPos>) -> Result<bool, Error> {
        Ok(host::chest_mob(
            self.world.to_wit(),
            crate::blocks::moving::word(at.into()),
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
