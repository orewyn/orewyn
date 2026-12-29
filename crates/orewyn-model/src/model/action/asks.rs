//! What an action hands to plugins besides its plain values.

use serde::{Deserialize, Serialize};

/// A plugin's command from a sign.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct SignCommand {
    /// The command line.
    pub line: String,
    /// The sign.
    pub sign: [i32; 3],
}

/// A `custom` click event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct CustomClick {
    /// The `namespace:path`.
    pub id: String,
    /// What it carries, as SNBT.
    pub payload: Option<String>,
    /// The sign that was clicked; `None` for a click in the client.
    pub sign: Option<[i32; 3]>,
}

/// An argument of a plugin's command that a player is typing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandSuggest {
    /// What the answer names.
    pub ticket: u32,
    /// The line up to the cursor, without its `/`.
    pub line: String,
    /// The declaration of the command.
    pub pattern: String,
    /// The name of the argument.
    pub argument: String,
    /// What is typed of it.
    pub typed: String,
}

/// An item that a creative client sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct CreativeItem {
    /// The ID in the item registry.
    pub item: i32,
    /// How many.
    pub count: i32,
    /// The `damage` component.
    pub damage: u32,
    /// The other components that the edge understands, as a network NBT compound.
    pub components: Vec<u8>,
}
