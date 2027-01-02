//! What plugins ask single viewers to see in place of a player.

use std::sync::Arc;

use orewyn_contracts::contracts::Handle;

use super::{Op, Sender, Worlds};
use crate::kernel::store::EntityId;
use crate::model::Disguise;

/// One change of who sees a player as what.
#[derive(Debug)]
pub struct DisguiseChange {
    /// The plugin that asks.
    pub plugin: String,
    /// Whom it is for; `None` is everyone, also those who join later.
    pub viewer: Option<EntityId>,
    /// Who looks different.
    pub player: EntityId,
    /// What is seen; `None` ends the disguise.
    pub look: Option<Arc<Disguise>>,
}

impl Worlds {
    /// Asks to change what one player, or everyone, sees in place of `player`.
    ///
    /// # Errors
    ///
    /// A handle that is not live, or a player as its own viewer.
    pub fn set_disguise(
        &self,
        by: &Sender<'_>,
        viewer: Option<Handle>,
        player: Handle,
        look: Option<Disguise>,
    ) -> Result<(), String> {
        let viewer = viewer.map(|v| self.player(v)).transpose()?;
        let player = self.player(player)?;
        if viewer == Some(player) {
            return Err("a player cannot be disguised for itself".to_owned());
        }
        let change = DisguiseChange {
            plugin: by.plugin.to_owned(),
            viewer,
            player,
            look: look.map(Arc::new),
        };
        self.push(by, Op::Disguise(change))
    }
}
