//! The line of a player's fishing rod: where its bobber is, and the bite that a plugin puts
//! on it. Turn `vanilla:fishing` off to run fishing alone.

use crate::Vec3;
use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::items::Item;
use crate::world::host::players::{change, state};

/// The bobber of a player, as the last tick left it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FishingLine {
    /// Where the bobber is.
    pub position: Vec3,
    /// Its velocity in blocks per tick.
    pub velocity: Vec3,
    /// The share of its block that water fills around it. It is 0 out of water.
    pub water_depth: f64,
    /// Whether it lies on the ground.
    pub on_ground: bool,
    /// The level of Lure on the rod.
    pub lure: u32,
    /// The level of Luck of the Sea on the rod.
    pub luck: u32,
    /// Whether a bite is on.
    pub biting: bool,
}

impl Ctx {
    /// The bobber of the player's fishing rod, or `None` without one.
    ///
    /// # Errors
    ///
    /// When the handle is stale or `host:players/state` is missing.
    pub fn fishing_line(&self, player: PlayerHandle) -> Result<Option<FishingLine>, Error> {
        Ok(state::fishing(player.to_wit())?.map(|b| FishingLine {
            position: [b.x, b.y, b.z].into(),
            velocity: [b.vx, b.vy, b.vz].into(),
            water_depth: b.depth,
            on_ground: b.on_ground,
            lure: b.lure,
            luck: b.luck,
            biting: b.biting,
        }))
    }

    /// Puts a bite on the player's line. The bobber dips, and a reel flings `catch` to the
    /// player with `experience` points and costs the rod `wear` durability. It lasts until
    /// [`Ctx::end_bite`]. Needs `host:players/change`.
    ///
    /// The splash and the particles of a bite are yours to show.
    ///
    /// # Errors
    ///
    /// When the handle is stale, an item does not exist, `experience` passes 100000,
    /// `wear` passes 1000 or the permission is missing.
    pub fn bite(
        &mut self,
        player: PlayerHandle,
        catch: &[Item],
        experience: u32,
        wear: u32,
    ) -> Result<(), Error> {
        let bytes = crate::inventory::packed_from(catch)?;
        Ok(change::bite(player.to_wit(), &bytes, experience, wear)?)
    }

    /// Ends the bite on the player's line, so that a reel brings nothing up.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn end_bite(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(change::end_bite(player.to_wit())?)
    }
}
