//! What a client said about itself, and the connection's latency.

use crate::npcs::Skin;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// What the client sent in configuration, with the settings it sent since.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "the flags of the client's settings"
)]
pub struct ClientInfo {
    /// The brand from `minecraft:brand`, such as `vanilla`. It is empty if there is none.
    pub brand: String,
    /// The channels from `minecraft:register`, in the order sent.
    pub channels: Vec<String>,
    /// The language, such as `en_us`.
    pub locale: String,
    /// The view distance in chunks.
    pub view_distance: u8,
    /// `full`, `system` or `hidden`.
    pub chat_mode: String,
    /// Whether chat shows colours.
    pub chat_colors: bool,
    /// The bits of the visible skin parts.
    pub skin_parts: u8,
    /// The signed skin the player joined with. It is `None` without one, as in offline mode
    /// without proxy forwarding.
    pub skin: Option<Skin>,
    /// `left` or `right`.
    pub main_hand: String,
    /// Whether the client filters text.
    pub text_filtering: bool,
    /// Whether the player allows a listing in the server list sample.
    pub allows_listing: bool,
    /// `all`, `decreased` or `minimal`.
    pub particles: String,
}

#[cfg_attr(
    not(orewyn_worlds),
    allow(dead_code, reason = "used by the world calls")
)]
impl ClientInfo {
    // ponytail: the host sends `key=value` lines because contract values
    // have no records yet. Upgrade path: a WIT record.
    pub(crate) fn from_text(text: &str) -> Self {
        let mut c = Self::default();
        for (k, v) in text.lines().filter_map(|l| l.split_once('=')) {
            match k {
                "brand" => c.brand = v.to_string(),
                "channels" => c.channels = v.split_whitespace().map(ToString::to_string).collect(),
                "locale" => c.locale = v.to_string(),
                "view-distance" => c.view_distance = v.parse().unwrap_or(0),
                "chat-mode" => c.chat_mode = v.to_string(),
                "chat-colors" => c.chat_colors = v == "true",
                "skin-parts" => c.skin_parts = v.parse().unwrap_or(0),
                "skin" => {
                    c.skin = v.split_once(' ').map(|(value, signature)| Skin {
                        value: value.to_string(),
                        signature: signature.to_string(),
                    });
                }
                "main-hand" => c.main_hand = v.to_string(),
                "text-filtering" => c.text_filtering = v == "true",
                "allows-listing" => c.allows_listing = v == "true",
                "particles" => c.particles = v.to_string(),
                _ => {}
            }
        }
        c
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use super::ClientInfo;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::world::host::clients::read;

    impl Ctx {
        /// What a player's client said about itself: brand, channels, settings.
        /// Needs `host:clients/read`.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn client_info(&self, player: PlayerHandle) -> Result<ClientInfo, Error> {
            Ok(ClientInfo::from_text(&read::client_info(player.to_wit())?))
        }

        /// The round trip of the player's last answered keep-alive in
        /// milliseconds, or `None` before the first. Needs `host:clients/read`.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn latency(&self, player: PlayerHandle) -> Result<Option<u32>, Error> {
            Ok(u32::try_from(read::latency(player.to_wit())?).ok())
        }

        /// The player's operator level from `ops.json`, 1 to 4, or 0 for a
        /// player who is not an operator. Needs `host:clients/read`.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn operator_level(&self, player: PlayerHandle) -> Result<u8, Error> {
            Ok(u8::try_from(read::operator_level(player.to_wit())?).unwrap_or(u8::MAX))
        }

        /// Whether the player has a named permission that a plugin declares in
        /// `named-permissions`, or that an expression of `named-permission-patterns` matches. What a plugin allows or denies ([`crate::permissions`])
        /// decides, and without it the operator level.
        ///
        /// # Errors
        ///
        /// When the handle is stale or no plugin declares the permission.
        pub fn has_permission(&self, player: PlayerHandle, name: &str) -> Result<bool, Error> {
            Ok(read::has_permission(player.to_wit(), name)?)
        }
    }
}
