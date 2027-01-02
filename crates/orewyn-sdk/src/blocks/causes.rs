//! What a plugin causes in a world, through `host:blocks/write`. Each happens at the end of
//! the tick and raises the events that vanilla's own cause raises.

use crate::answer::Ticket;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::{PlayerHandle, WorldHandle};
use crate::world::host::blocks::write;
use crate::{BlockPos, Vec3};

/// How an explosion behaves.
#[derive(Debug, Clone, Copy)]
pub struct Explosion {
    /// Its strength, at most 16. The strength of TNT is 4.
    pub power: f32,
    /// Whether it lights fires where it reaches.
    pub fire: bool,
    /// Whether it takes blocks, which drop their loot. It always hurts and pushes.
    pub breaks_blocks: bool,
}

impl Ctx {
    /// Makes an explosion at a point. At most 16 in one tick.
    ///
    /// # Errors
    ///
    /// When the world handle is stale, the power is out of range, the limit is passed or the
    /// permission is missing.
    pub fn explode(
        &mut self,
        world: WorldHandle,
        at: impl Into<Vec3>,
        explosion: Explosion,
    ) -> Result<(), Error> {
        let at: Vec3 = at.into();
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "saturates; the host refuses what is out of range"
        )]
        let power = (explosion.power * 100.0 + 0.5) as u32;
        let Vec3 { x, y, z } = at;
        Ok(write::explode(
            world.to_wit(),
            x,
            y,
            z,
            power,
            explosion.fire,
            explosion.breaks_blocks,
        )?)
    }

    /// Strikes lightning at a point. A harmless bolt is only seen and heard.
    ///
    /// # Errors
    ///
    /// As [`Self::explode`].
    pub fn strike_lightning(
        &mut self,
        world: WorldHandle,
        at: impl Into<Vec3>,
        harmless: bool,
    ) -> Result<(), Error> {
        let at: Vec3 = at.into();
        let Vec3 { x, y, z } = at;
        Ok(write::strike_lightning(world.to_wit(), x, y, z, harmless)?)
    }

    /// Breaks a block into its drops, and drops what it holds.
    ///
    /// # Errors
    ///
    /// As [`Self::explode`].
    pub fn break_naturally(
        &mut self,
        world: WorldHandle,
        at: impl Into<BlockPos>,
    ) -> Result<(), Error> {
        let BlockPos { x, y, z } = at.into();
        Ok(write::break_naturally(world.to_wit(), x, y, z)?)
    }

    /// Gives a block one dose of bone meal. The answer arrives after the end of the tick at
    /// `#[orewyn::grew]`. It is `false` when the block did not take it or its chunk is not
    /// loaded. A roll that fails still takes it.
    ///
    /// # Errors
    ///
    /// As [`Self::explode`].
    pub fn bone_meal(
        &mut self,
        world: WorldHandle,
        at: impl Into<BlockPos>,
    ) -> Result<Ticket, Error> {
        let BlockPos { x, y, z } = at.into();
        Ok(Ticket(write::bone_meal(world.to_wit(), x, y, z)?))
    }

    /// Grows the tree of the sapling, azalea or mushroom at a block at once, by the plugin that
    /// claims `grow-tree` of the block. Orewyn grows none itself. To grow one
    /// anywhere, set the sapling with [`Self::set_blocks`] first, in the same call.
    ///
    /// The answer arrives after the end of the tick at `#[orewyn::grew]`. It is `false` when
    /// nothing grew.
    ///
    /// # Errors
    ///
    /// As [`Self::explode`].
    pub fn grow_tree(
        &mut self,
        world: WorldHandle,
        at: impl Into<BlockPos>,
    ) -> Result<Ticket, Error> {
        let BlockPos { x, y, z } = at.into();
        Ok(Ticket(write::grow_tree(world.to_wit(), x, y, z)?))
    }

    /// Asks for the blocks of a world outside a hook. Orewyn calls `#[orewyn::visited]` with
    /// `at` at the end of the tick. Its `level` spawns, counts, reads and writes as in a
    /// hook of a claimed block. Use it for what no block does, such as the spawner of a spawner
    /// minecart.
    ///
    /// Your plugin must claim a hook of a block in `[plugin.blocks]` that is not a station
    /// hook. Without one nothing happens. Needs `host:blocks/behaviour` too.
    ///
    /// # Errors
    ///
    /// As [`Self::explode`].
    pub fn visit(&mut self, world: WorldHandle, at: impl Into<BlockPos>) -> Result<(), Error> {
        let BlockPos { x, y, z } = at.into();
        Ok(write::visit(world.to_wit(), x, y, z)?)
    }

    /// Plays a vanilla level event at a block, such as 2003 for an eye of ender that
    /// shatters. `data` is what the event takes, or 0. Those near see and hear it, and nothing
    /// happens where no chunk is loaded. In a block hook,
    /// `Level::effect` does the same.
    ///
    /// # Errors
    ///
    /// As [`Self::explode`].
    pub fn play_level_event(
        &mut self,
        world: WorldHandle,
        at: impl Into<BlockPos>,
        event: i32,
        data: i32,
    ) -> Result<(), Error> {
        let BlockPos { x, y, z } = at.into();
        Ok(write::level_event(world.to_wit(), x, y, z, event, data)?)
    }

    /// As [`Self::play_level_event`], for those near but `player`, whose client has shown it
    /// already, such as the particles of a use that it predicted. Nor do those who do not see
    /// `player` get it.
    ///
    /// # Errors
    ///
    /// As [`Self::explode`], and when the handle of `player` is stale.
    pub fn play_level_event_except(
        &mut self,
        world: WorldHandle,
        at: impl Into<BlockPos>,
        event: i32,
        data: i32,
        player: PlayerHandle,
    ) -> Result<(), Error> {
        let BlockPos { x, y, z } = at.into();
        Ok(write::level_event_except(
            world.to_wit(),
            x,
            y,
            z,
            event,
            data,
            player.to_wit(),
        )?)
    }
}
