//! Nicknames: the name that others see in place of a player's account name. Needs
//! `host:players/nickname`.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn nick(ctx: &mut Ctx, player: PlayerHandle, name: &str) -> Result<(), Error> {
//!     ctx.set_nickname(player, Some(name))
//! }
//! # let _ = nick;
//! ```

use alloc::string::String;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::world::host::players::nickname;

impl Ctx {
    /// The nickname that a plugin gave a player, if any, as the last tick left it.
    /// [`Ctx::player_name`] is the account name. Needs `host:players/nickname`.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn nickname(&self, player: PlayerHandle) -> Result<Option<String>, Error> {
        Ok(nickname::get(player.to_wit())?)
    }

    /// Gives a player a nickname, or takes it away with `None`. Others see it above the
    /// head, in the tab list and in the messages of Orewyn. It ends when the player quits
    /// and when the plugin stops. Needs `host:players/nickname`.
    ///
    /// # Errors
    ///
    /// For a name that is not 1 to 16 visible ASCII characters. For the account name or
    /// nickname of another player who is online. For a stale handle or a missing
    /// permission.
    pub fn set_nickname(&mut self, player: PlayerHandle, name: Option<&str>) -> Result<(), Error> {
        Ok(nickname::set(player.to_wit(), name)?)
    }
}
