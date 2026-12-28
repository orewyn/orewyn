//! Where the sound of a client change comes from.

use crate::kernel::store::EntityId;

/// The entity a sound comes from.
#[derive(Debug, Clone, PartialEq)]
pub enum SoundSource {
    /// A player.
    Player(EntityId),
    /// The plugin's NPC with this number, in the listener's world.
    Npc {
        /// The plugin.
        plugin: String,
        /// Its number for the NPC.
        number: u32,
    },
}
