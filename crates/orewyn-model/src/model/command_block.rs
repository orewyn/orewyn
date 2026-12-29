//! What the screen of a command block or of a command block minecart sends.

use uuid::Uuid;

/// The kind of a command block, which is its block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CommandBlockMode {
    /// `minecraft:chain_command_block`.
    Chain,
    /// `minecraft:repeating_command_block`.
    Repeating,
    /// `minecraft:command_block`.
    Impulse,
}

/// Whose screen it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CommandHolder {
    /// A command block, with what only its screen sets.
    Block {
        /// The block.
        pos: [i32; 3],
        /// Its kind.
        mode: CommandBlockMode,
        /// Whether it runs only after the block behind it succeeded.
        conditional: bool,
        /// Whether it runs without redstone.
        always_active: bool,
    },
    /// A command block minecart.
    Cart {
        /// The number that the client knows it by.
        entity: u64,
        /// Its UUID. The kernel fills it in; a client sends nil.
        uuid: Uuid,
    },
}

/// A command that a player set.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CommandSet {
    /// The block or the cart.
    pub holder: CommandHolder,
    /// The world of the player. The kernel fills it in; a client sends none.
    pub world: String,
    /// The command as typed.
    pub command: String,
    /// Whether the screen keeps the last output.
    pub track_output: bool,
}
