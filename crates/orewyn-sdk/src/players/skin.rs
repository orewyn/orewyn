//! Skins: what others see of a player in place of their own skin. Needs
//! `host:players/skin`.
//!
//! ```
//! use orewyn::npcs::Skin;
//! use orewyn::prelude::*;
//!
//! fn uniform(ctx: &mut Ctx, player: PlayerHandle, team: &Skin) -> Result<(), Error> {
//!     ctx.set_skin(player, Some(team))
//! }
//! # let _ = uniform;
//! ```

use alloc::format;

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::npcs::Skin;
use crate::world::host::players::skin;

impl Ctx {
    /// The skin that a plugin gave a player, if any, as the last tick left it. The skin
    /// that the player joined with is in [`Ctx::client_info`]. Needs `host:players/skin`.
    ///
    /// # Errors
    ///
    /// When the handle is stale or the permission is missing.
    pub fn skin(&self, player: PlayerHandle) -> Result<Option<Skin>, Error> {
        let given = skin::get(player.to_wit())?;
        Ok(given.and_then(|text| Skin::parse(&text)))
    }

    /// Has others see a player with another skin, or with their own for `None`. It ends
    /// when the player quits and when the plugin stops. The player sees their own skin.
    /// Needs `host:players/skin`.
    ///
    /// # Errors
    ///
    /// For a value or a signature that is not base64 or is too long. For a stale handle
    /// or a missing permission.
    pub fn set_skin(&mut self, player: PlayerHandle, skin: Option<&Skin>) -> Result<(), Error> {
        let text = skin.map(|s| format!("{} {}", s.value, s.signature));
        Ok(skin::set(player.to_wit(), text.as_deref())?)
    }
}
