//! The resource packs that plugins send to a player
//! ([ADR-0341](../../../docs/adr/ADR-0341-plugin-resource-packs.md)).

use serde::{Deserialize, Serialize};

use crate::model::Text;

/// How many packs a plugin can have at a player: it numbers them from 0.
pub const PACKS_PER_PLUGIN: u8 = 16;

/// A pack that a plugin offers to a player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct PackOffer {
    /// The plugin's number for the pack.
    pub number: u8,
    /// An `https` URL.
    pub url: String,
    /// SHA-1 of the file, 40 lower-case hex digits.
    pub sha1: String,
    /// Disconnect a player who declines.
    pub required: bool,
    /// Shown when the client asks the player.
    pub prompt: Option<Text>,
}

/// What the kernel asks the edge to do with a plugin's pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackCommand {
    /// Offer the pack, in place of one with the same number.
    Push {
        /// The plugin's ID.
        plugin: String,
        /// The pack.
        offer: Box<PackOffer>,
    },
    /// Take the plugin's pack with this number off the client.
    Pop {
        /// The plugin's ID.
        plugin: String,
        /// The pack's number.
        number: u8,
    },
}

/// What a client says happened to a pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackState {
    /// The pack is in use.
    Loaded,
    /// The player said no.
    Declined,
    /// The download failed, also when the hash does not match.
    FailedDownload,
    /// The player said yes.
    Accepted,
    /// The download is done.
    Downloaded,
    /// The client does not take the URL.
    InvalidUrl,
    /// The client could not load the pack.
    FailedReload,
    /// The client dropped the pack.
    Discarded,
}

/// `orewyn:player/resource-pack`: the client's word on a plugin's pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct PackAnswer {
    /// The ID of the plugin that sent the pack.
    pub plugin: String,
    /// The plugin's number for the pack.
    pub number: u8,
    /// What happened.
    pub state: PackState,
}
