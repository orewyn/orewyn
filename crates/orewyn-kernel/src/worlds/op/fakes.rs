//! What plugins ask about fake blocks.

use crate::model::Fake;
use orewyn_contracts::contracts::Handle;

use super::Op;
use crate::kernel::store::EntityId;
use crate::kernel::worlds::{Sender, Worlds};

/// One change of a player's fake blocks.
#[derive(Debug)]
pub enum FakeChange {
    /// Shows these instead of the blocks of the world.
    Set(Vec<([i32; 3], Fake)>),
    /// Takes this plugin's fakes at these positions away.
    Clear(Vec<[i32; 3]>),
    /// Takes all of this plugin's fakes away.
    ClearAll,
}

/// A change of fake blocks, and who asked for it for whom.
#[derive(Debug)]
pub struct FakeRequest {
    /// The plugin that asked.
    pub plugin: String,
    /// Whose client.
    pub viewer: EntityId,
    /// The change.
    pub change: FakeChange,
}

impl Worlds {
    /// Asks to change the fake blocks that one player sees.
    ///
    /// # Errors
    ///
    /// A handle that is not a live player.
    pub fn fake(&self, by: &Sender<'_>, viewer: Handle, change: FakeChange) -> Result<(), String> {
        let viewer = self.player(viewer)?;
        let plugin = by.plugin.to_owned();
        let request = FakeRequest {
            plugin,
            viewer,
            change,
        };
        self.push(by, Op::Fake(request))
    }
}
