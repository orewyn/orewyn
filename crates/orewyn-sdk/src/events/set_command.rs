//! `orewyn:player/set-command`.

use super::decl::event;
use alloc::string::String;

use crate::handles::PlayerHandle;
use crate::{BlockPos, Uuid};

/// The kind of a command block, which is its block.
// closed: vanilla has these three command blocks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// twin type: the SDK's events name only the SDK's own types
pub enum CommandBlockMode {
    /// `minecraft:chain_command_block`.
    Chain,
    /// `minecraft:repeating_command_block`.
    Repeating,
    /// `minecraft:command_block`.
    Impulse,
}

/// Whose screen a command was set on.
// closed: only a command block and its minecart have the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// twin type: the SDK names a cart by its UUID, the instance also by its entity
pub enum CommandHolder {
    /// A command block, with what only its screen sets.
    Block {
        /// The block.
        pos: BlockPos,
        /// Its kind.
        mode: CommandBlockMode,
        /// Whether it runs only after the block behind it succeeded.
        conditional: bool,
        /// Whether it runs without redstone.
        always_active: bool,
    },
    /// The command block minecart with this UUID.
    Cart(Uuid),
}

/// `orewyn:player/set-command`: an operator in creative mode set a command on the screen of a
/// command block or of a command block minecart. React to it. The instance keeps nothing of
/// it: the plugin writes the block, or the data of the cart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerSetCommand {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The block or the cart.
    pub holder: CommandHolder,
    /// The ID of its world.
    pub world: String,
    /// The command as typed.
    pub command: String,
    /// Whether the screen keeps the last output.
    pub track_output: bool,
}

event! {
    PlayerSetCommand => "orewyn:player/set-command";
}
