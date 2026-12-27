//! Resource packs that a plugin offers to a player in play
//! (`host:resource-packs/write`). What the client does with one raises `orewyn:player/resource-pack`
//! ([`crate::events::PlayerResourcePack`]).
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn offer(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let pack = ResourcePack::new("https://example.com/p.zip", "da39a3ee5e6b4b0d3255bfef95601890afd80709")
//!         .required(true)
//!         .prompt(Text::plain("Needed for this arena"));
//!     ctx.send_resource_pack(player, 0, &pack)
//! }
//! # let _ = offer;
//! ```

use alloc::string::String;

use crate::text::Text;

/// A resource pack to offer.
#[derive(Debug, Clone)]
#[cfg_attr(
    not(orewyn_worlds),
    allow(dead_code, reason = "read by the calls of a world plugin")
)]
pub struct ResourcePack {
    url: String,
    sha1: String,
    required: bool,
    prompt: Option<Text>,
}

impl ResourcePack {
    /// The pack at an `https` URL, whose file has the SHA-1 `sha1` (40 hex
    /// digits). The client, not the instance, downloads it.
    #[must_use]
    pub fn new(url: impl Into<String>, sha1: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            sha1: sha1.into(),
            required: false,
            prompt: None,
        }
    }

    /// Disconnects a player who declines it.
    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// The text the client shows when it asks the player.
    #[must_use]
    pub fn prompt(mut self, prompt: Text) -> Self {
        self.prompt = Some(prompt);
        self
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use super::ResourcePack;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::text::Text;
    use crate::world::host::resource_packs::write;

    impl Ctx {
        /// Offers a player a resource pack, in place of this plugin's pack with
        /// the same number. A plugin numbers its packs from 0 to 15.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the URL is not `https`, or the hash is not a
        /// SHA-1. Also when the number is above 15 or the permission is missing.
        pub fn send_resource_pack(
            &mut self,
            player: PlayerHandle,
            number: u8,
            pack: &ResourcePack,
        ) -> Result<(), Error> {
            let prompt = pack.prompt.as_ref().map(Text::to_wire);
            Ok(write::offer(
                player.to_wit(),
                number,
                &pack.url,
                &pack.sha1,
                pack.required,
                &prompt.unwrap_or_default(),
            )?)
        }

        /// Takes this plugin's pack with this number off the player's client.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the number is above 15 or the permission
        /// is missing.
        pub fn remove_resource_pack(
            &mut self,
            player: PlayerHandle,
            number: u8,
        ) -> Result<(), Error> {
            Ok(write::remove(player.to_wit(), number)?)
        }
    }
}
