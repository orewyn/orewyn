//! Waypoints: what the locator bar of other players shows of a player. Needs
//! `host:players/state` to read and `host:players/change` to change.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn paint(ctx: &mut Ctx) -> Result<(), Error> {
//!     for (player, waypoint) in ctx.waypoints()? {
//!         ctx.set_waypoint(player, Some(0xff_5555), &waypoint.style)?;
//!     }
//!     Ok(())
//! }
//! # let _ = paint;
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::world::host::players::{change, state};

/// A player's waypoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Waypoint {
    /// Whether clients show it: not while the player crouches or wears a head or a carved
    /// pumpkin.
    pub transmits: bool,
    /// `0xRRGGBB`, or `None` for the colour that the client picks.
    pub color: Option<u32>,
    /// A key in the client's waypoint style assets.
    pub style: String,
}

impl Ctx {
    /// A player's waypoint, as the last tick left it.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn waypoint(&self, player: PlayerHandle) -> Result<Waypoint, Error> {
        let row = state::waypoint(player.to_wit())?;
        Ok(Waypoint {
            transmits: row.transmits,
            color: row.color,
            style: row.style,
        })
    }

    /// The waypoints that are on the locator bar now, of every world.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn waypoints(&self) -> Result<Vec<(PlayerHandle, Waypoint)>, Error> {
        let mut found = Vec::new();
        for player in self.online_players()? {
            let waypoint = self.waypoint(player)?;
            if waypoint.transmits {
                found.push((player, waypoint));
            }
        }
        Ok(found)
    }

    /// Draws a player's waypoint in a colour and a style, such as `minecraft:default`. It
    /// is kept with the player's data.
    ///
    /// # Errors
    ///
    /// When the handle is stale, the colour is above `0xffffff`, the style is no ID or the
    /// permission is missing.
    pub fn set_waypoint(
        &mut self,
        player: PlayerHandle,
        color: Option<u32>,
        style: &str,
    ) -> Result<(), Error> {
        Ok(change::set_waypoint(player.to_wit(), color, style)?)
    }
}
