//! What plugins ask of the links of the pause menu.

use crate::plugin::contracts::Handle;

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
}
