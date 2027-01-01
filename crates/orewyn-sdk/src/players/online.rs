//! Who is online, and messages to many of them. Needs `host:players/read` to
//! read, and `host:display/write` to send.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn announce(ctx: &mut Ctx, winner: &str) -> Result<(), Error> {
//!     let Some(player) = ctx.player_named(winner)? else {
//!         return Ok(());
//!     };
//!     ctx.send_nearby_message(player.world, player.position, 30.0, "You saw it")?;
//!     ctx.send_message_for_all(format!("{} wins", player.name))?;
//!     Ok(())
//! }
//! # let _ = announce;
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::{PlayerHandle, WorldHandle};
use crate::text::Text;
use crate::world::host::players::read;
use crate::{Uuid, Vec3};

/// A player who is online, as the last tick left them.
#[derive(Debug, Clone, PartialEq)]
pub struct OnlinePlayer {
    /// The handle, which the calls about a player take.
    pub handle: PlayerHandle,
    /// The name that the player joined with.
    pub name: String,
    /// The UUID, which stays the same between visits.
    pub uuid: Uuid,
    /// The world that the player is in.
    pub world: WorldHandle,
    /// Where the player's feet are.
    pub position: Vec3,
    /// Where the player looks: 0 is south and 90 is west.
    pub yaw: f32,
    /// -90 is up and 90 is down.
    pub pitch: f32,
}

impl From<read::PlayerRow> for OnlinePlayer {
    fn from(row: read::PlayerRow) -> Self {
        Self {
            handle: PlayerHandle::from_wit(row.player),
            name: row.name,
            uuid: Uuid::halves(row.uuid_high, row.uuid_low),
            world: WorldHandle::from_wit(row.world),
            position: Vec3 {
                x: row.x,
                y: row.y,
                z: row.z,
            },
            yaw: row.yaw,
            pitch: row.pitch,
        }
    }
}

impl OnlinePlayer {
    /// Whether the player is in `world`, at most `radius` blocks from `point`.
    fn is_near(&self, world: WorldHandle, point: Vec3, radius: f64) -> bool {
        let (Vec3 { x, y, z }, at) = (self.position, point);
        let (dx, dy, dz) = (x - at.x, y - at.y, z - at.z);
        self.world == world && radius >= 0.0 && dx * dx + dy * dy + dz * dz <= radius * radius
    }
}

impl Ctx {
    /// Every player who is online, in any world, ordered by name. Needs
    /// `host:players/read`.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn players(&self) -> Result<Vec<OnlinePlayer>, Error> {
        Ok(read::online()?
            .into_iter()
            .map(OnlinePlayer::from)
            .collect())
    }

    /// The players that `/list` names to `viewer`, ordered by name: everyone online
    /// but those that a plugin unlisted from them with [`Ctx::hide_player`] or
    /// [`Ctx::hide_player_from_all`]. `None` is the console, which is told of
    /// everyone. A player is always listed to themselves. Needs `host:players/read`.
    ///
    /// ```
    /// use orewyn::prelude::*;
    ///
    /// fn list(ctx: &mut Ctx, cmd: &Command) -> Result<(), Error> {
    ///     let listed = ctx.players_listed_to(cmd.player().ok())?;
    ///     let names: Vec<String> = listed.into_iter().map(|p| p.name).collect();
    ///     cmd.succeed(ctx, names.join(", "));
    ///     Ok(())
    /// }
    /// # let _ = list;
    /// ```
    ///
    /// # Errors
    ///
    /// When the permission is missing, or the handle is stale.
    pub fn players_listed_to(
        &self,
        viewer: Option<PlayerHandle>,
    ) -> Result<Vec<OnlinePlayer>, Error> {
        let rows = read::listed_to(viewer.map(PlayerHandle::to_wit))?;
        Ok(rows.into_iter().map(OnlinePlayer::from).collect())
    }

    /// The player who is online with this name, whatever its capitals.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn player_named(&self, name: &str) -> Result<Option<OnlinePlayer>, Error> {
        let mut all = self.players()?.into_iter();
        Ok(all.find(|p| p.name.eq_ignore_ascii_case(name)))
    }

    /// The player who is online with this UUID.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn player_by_uuid(&self, uuid: Uuid) -> Result<Option<OnlinePlayer>, Error> {
        Ok(self.players()?.into_iter().find(|p| p.uuid == uuid))
    }

    /// The players of `world` who are at most `radius` blocks from `point`.
    ///
    /// # Errors
    ///
    /// When the permission is missing.
    pub fn players_near(
        &self,
        world: WorldHandle,
        point: impl Into<Vec3>,
        radius: f64,
    ) -> Result<Vec<OnlinePlayer>, Error> {
        let point = point.into();
        let mut all = self.players()?;
        all.retain(|p| p.is_near(world, point, radius));
        Ok(all)
    }

    /// Sends a system message to everyone who is online.
    ///
    /// # Errors
    ///
    /// When a permission is missing.
    pub fn send_message_for_all(&mut self, text: impl Into<Text>) -> Result<(), Error> {
        let all = self.players()?;
        self.tell_all(&all, &text.into())
    }

    /// Sends a system message to the players of one world.
    ///
    /// # Errors
    ///
    /// When a permission is missing.
    pub fn send_world_message(
        &mut self,
        world: WorldHandle,
        text: impl Into<Text>,
    ) -> Result<(), Error> {
        let mut all = self.players()?;
        all.retain(|p| p.world == world);
        self.tell_all(&all, &text.into())
    }

    /// Sends a system message to the players of `world` who are at most `radius`
    /// blocks from `point`.
    ///
    /// # Errors
    ///
    /// When a permission is missing.
    pub fn send_nearby_message(
        &mut self,
        world: WorldHandle,
        point: impl Into<Vec3>,
        radius: f64,
        text: impl Into<Text>,
    ) -> Result<(), Error> {
        let near = self.players_near(world, point, radius)?;
        self.tell_all(&near, &text.into())
    }

    fn tell_all(&mut self, players: &[OnlinePlayer], text: &Text) -> Result<(), Error> {
        players.iter().try_for_each(|p| self.tell(p.handle, text))
    }
}
