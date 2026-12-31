//! The living mobs near a point, whoever spawned them.

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::{NearMobRow, db};

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::items::{EquipmentSlot, Item, unpack};
use crate::world::host::entities::read;
use crate::{Uuid, Vec3};

/// One living mob, as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub struct NearMob {
    /// Its UUID, which names it in the `*_any` methods.
    pub uuid: Uuid,
    /// Its type, without `minecraft:`, such as `zombie`.
    pub kind: String,
    /// Its feet.
    pub position: Vec3,
    items: Vec<(u8, Item)>,
}

impl NearMob {
    /// What it holds or wears in a slot, as the last tick left it.
    #[must_use]
    pub fn worn(&self, slot: EquipmentSlot) -> Option<&Item> {
        let slot = slot as u8;
        self.items.iter().find(|(at, _)| *at == slot).map(|i| &i.1)
    }
}

impl Ctx {
    /// The living mobs within `radius` blocks of `center`, nearest first, as the last tick
    /// left them. It does not matter who spawned one: the instance, `/summon` or any plugin.
    /// Players, armour stands and dying mobs are left out. Needs `host:entities/read`.
    ///
    /// Which of them count, and how far up and down, is the plugin's rule:
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn zombie_near(ctx: &Ctx, world: WorldHandle, bed: Vec3) -> Result<bool, Error> {
    ///     let near = ctx.mobs_near(world, bed, 13.0)?;
    ///     Ok(near.iter().any(|mob| {
    ///         mob.kind == "zombie" && (mob.position.y - bed.y).abs() <= 5.0
    ///     }))
    /// }
    /// # let _ = zombie_near;
    /// ```
    ///
    /// # Errors
    ///
    /// When the handle is stale, a value is not finite or the permission is missing.
    pub fn mobs_near(
        &self,
        world: WorldHandle,
        center: impl Into<Vec3>,
        radius: f64,
    ) -> Result<Vec<NearMob>, Error> {
        let Vec3 { x, y, z } = center.into();
        let bytes = read::mobs(world.to_wit(), x, y, z, radius)?;
        let rows: Vec<NearMobRow> = db::decode(&bytes)
            .ok_or_else(|| Error::new("the instance sent a list that does not read"))?;
        let mob = |row: NearMobRow| {
            Ok(NearMob {
                uuid: Uuid(row.uuid),
                kind: row.kind,
                position: row.position,
                items: unpack(&row.items)?,
            })
        };
        rows.into_iter().map(mob).collect()
    }
}
