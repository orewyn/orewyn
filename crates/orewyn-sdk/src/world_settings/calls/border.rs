//! The calls of the world border, on [`Ctx`].

use crate::Vec3;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::WorldHandle;
use crate::world::host::worlds::{manage, read};
use crate::world_settings::{BorderHarm, WorldBorder};

impl Ctx {
    /// The world border. Needs `host:worlds/read`.
    ///
    /// # Errors
    ///
    /// When the world has not started yet.
    pub fn world_border(&self, world: WorldHandle) -> Result<WorldBorder, Error> {
        let b = read::border(world.to_wit())?;
        Ok(WorldBorder {
            center: Vec3::new(b.center_x, 0.0, b.center_z),
            size: b.size,
            target_size: b.target_size,
            ticks_left: u64::try_from(b.ticks_left).unwrap_or(0),
            harm: BorderHarm {
                damage_per_block: b.damage_per_block,
                safe_zone: b.safe_zone,
                warning_blocks: u32::try_from(b.warning_blocks).unwrap_or(0),
                warning_ticks: u32::try_from(b.warning_ticks).unwrap_or(0),
            },
        })
    }

    /// Moves the centre of the world border. Needs `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the centre is too far out.
    pub fn set_border_center(
        &mut self,
        world: WorldHandle,
        center: impl Into<Vec3>,
    ) -> Result<(), Error> {
        let Vec3 { x, z, .. } = center.into();
        Ok(manage::set_border_center(world.to_wit(), x, z)?)
    }

    /// Changes the width of the world border over `ticks` ticks. 0 is at once. Needs
    /// `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When the width is under 1 or over vanilla's largest.
    pub fn set_border_size(
        &mut self,
        world: WorldHandle,
        size: f64,
        ticks: u64,
    ) -> Result<(), Error> {
        Ok(manage::set_border_size(world.to_wit(), size, ticks)?)
    }

    /// Sets what the world border does past it and when it warns. Needs
    /// `host:worlds/manage`.
    ///
    /// # Errors
    ///
    /// When a number is negative.
    pub fn set_border_harm(&mut self, world: WorldHandle, harm: BorderHarm) -> Result<(), Error> {
        Ok(manage::set_border_harm(
            world.to_wit(),
            harm.damage_per_block,
            harm.safe_zone,
            harm.warning_blocks,
            harm.warning_ticks,
        )?)
    }
}
