//! Sleep and respawn points, for a plugin that runs them.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn nap(ctx: &mut Ctx, player: PlayerHandle, bed: BlockPos) -> Result<(), Error> {
//!     if ctx.bed(player)?.is_none() {
//!         ctx.sleep(player, bed)?;
//!     }
//!     Ok(())
//! }
//! # let _ = nap;
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::{PlayerHandle, WorldHandle};
use crate::world::host::players::{change, state};
use crate::{BlockPos, Rotation};

/// Where a player respawns.
#[derive(Debug, Clone, PartialEq)]
pub struct RespawnPoint {
    /// The ID of the world.
    pub world: String,
    /// The bed, anchor or place.
    pub block: BlockPos,
    /// The way the player then looks.
    pub rotation: Rotation,
    /// Holds with no bed and no charged respawn anchor at the block.
    pub forced: bool,
}

impl Ctx {
    /// A player's respawn point, or `None` for the spawn point of the world.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn respawn_point(&self, player: PlayerHandle) -> Result<Option<RespawnPoint>, Error> {
        Ok(
            state::respawn_point(player.to_wit())?.map(|p| RespawnPoint {
                world: p.world_id,
                block: BlockPos {
                    x: p.x,
                    y: p.y,
                    z: p.z,
                },
                rotation: Rotation {
                    yaw: p.yaw,
                    pitch: p.pitch,
                },
                forced: p.forced,
            }),
        )
    }

    /// Sets where a player respawns, with no message and no event.
    ///
    /// # Errors
    ///
    /// When a handle is stale, the rotation is not finite or the block is outside every world.
    pub fn set_respawn_point(
        &mut self,
        player: PlayerHandle,
        world: WorldHandle,
        block: BlockPos,
        rotation: Rotation,
        forced: bool,
    ) -> Result<(), Error> {
        let BlockPos { x, y, z } = block;
        let (player, world) = (player.to_wit(), world.to_wit());
        let Rotation { yaw, pitch } = rotation;
        Ok(change::set_respawn_point(
            player, world, x, y, z, yaw, pitch, forced,
        )?)
    }

    /// Makes a player respawn at the spawn point of the world again.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn clear_respawn_point(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(change::clear_respawn_point(player.to_wit())?)
    }

    /// Whether the player's hand can change the block at `at`, in its world. The core
    /// decides it: false in adventure and spectator mode and out of reach. False outside
    /// the world border and under spawn protection too. Ask it before you act on a dig
    /// that you cancel.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn can_build(&self, player: PlayerHandle, at: BlockPos) -> Result<bool, Error> {
        Ok(state::can_build(player.to_wit(), at.x, at.y, at.z)?)
    }

    /// The head of the bed that a player lies in.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn bed(&self, player: PlayerHandle) -> Result<Option<BlockPos>, Error> {
        Ok(state::bed(player.to_wit())?.map(|(x, y, z)| BlockPos { x, y, z }))
    }

    /// [`Ctx::bed`] of many players in one host call, in their order. Use it in a system
    /// that looks at every player.
    ///
    /// # Errors
    ///
    /// When a handle is stale or the permission is missing.
    pub fn beds(&self, players: &[PlayerHandle]) -> Result<Vec<Option<BlockPos>>, Error> {
        let packed = crate::handles::pack_players(players);
        Ok(state::beds(&packed)?
            .as_chunks::<13>()
            .0
            .iter()
            .map(|row| (row[0] != 0).then(|| bed_head(row)))
            .collect())
    }

    /// Lays a player in the bed with a half at `bed`, in the player's world.
    /// Light, monsters and reach are not asked. Does nothing when there is no
    /// free bed, or the player sleeps already, is dead or is a spectator.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the block is outside every world.
    pub fn sleep(&mut self, player: PlayerHandle, bed: BlockPos) -> Result<(), Error> {
        Ok(change::sleep(player.to_wit(), bed.x, bed.y, bed.z)?)
    }

    /// Gets a sleeper up.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn wake(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(change::wake(player.to_wit())?)
    }
}

/// The head of the bed in one row of `beds`.
fn bed_head(row: &[u8; 13]) -> BlockPos {
    let at = |i: usize| i32::from_le_bytes([row[i], row[i + 1], row[i + 2], row[i + 3]]);
    BlockPos {
        x: at(1),
        y: at(5),
        z: at(9),
    }
}
