//! What the management protocol asks the kernel, and what the instance tells
//! its clients. Each call is an input of a tick, so a replay needs no network.
//! The serialised names are those of the protocol.

mod notice;
mod rules;

use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub use notice::{Notice, PluginState, PluginStatus};
pub use rules::{RuleData, RuleState};

use crate::model::{Setting, SettingName};

/// A player that the management protocol names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManagedPlayer {
    /// The UUID.
    pub id: Uuid,
    /// The name.
    pub name: String,
}

/// A player as a client names one: by ID, or by name when there is no ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerRef {
    /// The UUID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<Uuid>,
    /// The name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// What a call does to one list. Every call answers with the list after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ListCall<T, K> {
    /// Only read it.
    Get,
    /// Replace the whole list.
    Set(Vec<T>),
    /// Add entries, or replace those with the same key.
    Add(Vec<T>),
    /// Remove entries.
    Remove(Vec<K>),
    /// Remove every entry.
    Clear,
}

/// An operator: what `operators` sends, and the result of an edit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OperatorRecord {
    /// Who.
    pub player: ManagedPlayer,
    /// The operator level, 0 to 4.
    pub permission_level: u8,
    /// Whether the player may join a full instance.
    pub bypasses_player_limit: bool,
}

/// An operator to add. A missing value keeps the default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OperatorEdit {
    /// Who.
    pub player: PlayerRef,
    /// The operator level; the level of `op` when missing.
    #[serde(default)]
    pub permission_level: Option<u8>,
    /// Kept as it was when missing.
    #[serde(default)]
    pub bypasses_player_limit: Option<bool>,
}

/// A banned player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BanRecord {
    /// Who.
    pub player: ManagedPlayer,
    /// Why.
    pub reason: String,
    /// Who gave the ban.
    pub source: String,
    /// When it ends, ISO 8601; `None` for never.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
}

/// A player to ban.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BanEdit {
    /// Who.
    pub player: PlayerRef,
    /// Why.
    #[serde(default)]
    pub reason: Option<String>,
    /// Who gives the ban.
    #[serde(default)]
    pub source: Option<String>,
    /// When it ends, ISO 8601.
    #[serde(default)]
    pub expires: Option<String>,
}

/// A banned address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct IpBanRecord {
    /// The address.
    pub ip: IpAddr,
    /// Why.
    pub reason: String,
    /// Who gave the ban.
    pub source: String,
    /// When it ends, ISO 8601; `None` for never.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
}

/// An address to ban: given, or that of a player online.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IpBanEdit {
    /// The address.
    #[serde(default)]
    pub ip: Option<String>,
    /// A player online, when there is no address.
    #[serde(default)]
    pub player: Option<PlayerRef>,
    /// Why.
    #[serde(default)]
    pub reason: Option<String>,
    /// Who gives the ban.
    #[serde(default)]
    pub source: Option<String>,
    /// When it ends, ISO 8601.
    #[serde(default)]
    pub expires: Option<String>,
}

/// A text for a client: literal, or one that it translates itself.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    /// The text as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub literal: Option<String>,
    /// The translation key; it wins over `literal`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translatable: Option<String>,
    /// What fills the translation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub translatable_params: Vec<String>,
}

impl Message {
    /// A translation key with no parameters.
    #[must_use]
    pub fn key(key: &str) -> Self {
        Self {
            translatable: Some(key.to_owned()),
            ..Self::default()
        }
    }
}

/// A player to disconnect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kick {
    /// Who.
    pub player: PlayerRef,
    /// What the player reads.
    #[serde(default)]
    pub message: Option<Message>,
}

/// A message for players: in the chat, or above the hotbar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemMessage {
    /// What they read.
    pub message: Message,
    /// Above the hotbar rather than in the chat.
    pub overlay: bool,
    /// Who reads it; every player when missing.
    #[serde(default)]
    pub receiving_players: Option<Vec<PlayerRef>>,
}

/// One call of a management client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ManagementCall {
    /// Who is online.
    Status,
    /// Disconnect players.
    Kick(Vec<Kick>),
    /// The whitelist.
    Allowlist(ListCall<PlayerRef, PlayerRef>),
    /// The operators.
    Operators(ListCall<OperatorEdit, PlayerRef>),
    /// The banned players.
    Bans(ListCall<BanEdit, PlayerRef>),
    /// The banned addresses.
    IpBans(ListCall<IpBanEdit, String>),
    /// Save the worlds and the players.
    Save,
    /// Stop the instance.
    Stop,
    /// Show a message to players.
    SystemMessage(SystemMessage),
    /// The game rules of the default world.
    GameRules,
    /// Change a game rule of the default world.
    UpdateGameRule(RuleState),
    /// Read one setting.
    Setting(SettingName),
    /// Change one setting.
    SetSetting(Setting),
    /// The difficulty of the default world; with a value, every world gets it first.
    Difficulty(Option<crate::model::Difficulty>),
}

/// What the kernel answers to a [`ManagementCall`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManagementReply {
    /// Players, by name: those online, or the whitelist.
    Players(Vec<ManagedPlayer>),
    /// The players that were kicked, as the call named them.
    Kicked(Vec<PlayerRef>),
    /// The operators, by name.
    Operators(Vec<OperatorRecord>),
    /// The banned players, by name.
    Bans(Vec<BanRecord>),
    /// The banned addresses.
    IpBans(Vec<IpBanRecord>),
    /// Whether the call did all it was asked.
    Done(bool),
    /// Game rules: all of them, or the one that a call changed.
    Rules(Vec<RuleState>),
    /// A setting with its value.
    Setting(Setting),
    /// The difficulty of the default world.
    Difficulty(crate::model::Difficulty),
    /// The call was refused, with why.
    Refused(String),
}
