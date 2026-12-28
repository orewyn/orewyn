//! What plugins ask a client to take beside the game: the links of the pause
//! menu and resource packs.

use crate::kernel::packs::PackChange;
use orewyn_contracts::contracts::Handle;

use super::{Op, Sender, Worlds};

impl Worlds {
    /// Asks to set the links of a player, or of everyone without one; no
    /// links take the plugin's own away again.
    ///
    /// # Errors
    ///
    /// A stale handle.
    pub fn server_links(
        &self,
        by: &Sender<'_>,
        player: Option<Handle>,
        links: Option<Vec<(String, String)>>,
    ) -> Result<(), String> {
        let player = player.map(|p| self.player(p)).transpose()?;
        let plugin = by.plugin.to_string();
        self.push(
            by,
            Op::ServerLinks {
                plugin,
                player,
                links,
            },
        )
    }

    /// Asks to offer a player a resource pack, or to take one away.
    ///
    /// # Errors
    ///
    /// A stale handle.
    pub fn resource_pack(
        &self,
        by: &Sender<'_>,
        player: Handle,
        change: PackChange,
    ) -> Result<(), String> {
        let player = self.player(player)?;
        let plugin = by.plugin.to_string();
        self.push(
            by,
            Op::ResourcePack {
                plugin,
                player,
                change,
            },
        )
    }
}
