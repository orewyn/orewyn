//! The server list entry, as the edge asks for it and plugins change it.

use uuid::Uuid;

use crate::model::profile::ConnectionInfo;
use crate::model::text::Text;

/// One line of the hover list over the player count.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SampleEntry {
    /// The shown text. It can be any text, not only a player name.
    pub name: String,
    /// The UUID that goes with it.
    pub uuid: Uuid,
}

/// A whole server list entry.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StatusView {
    /// The description.
    pub motd: Text,
    /// The version text.
    pub version_name: String,
    /// The protocol number. A number that differs from the client's shows `version_name` in red.
    pub protocol: i32,
    /// The left number of the player count.
    pub online: u32,
    /// The right number of the player count.
    pub max: u32,
    /// The hover list.
    pub sample: Vec<SampleEntry>,
    /// The icon as PNG bytes, 64 x 64.
    pub favicon: Option<Vec<u8>>,
}

/// What the edge raises for each status request.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StatusRequest {
    /// What the handshake said.
    pub connection: ConnectionInfo,
    /// Players online now.
    pub online: u32,
    /// The entry the edge sends with no plugins.
    pub defaults: StatusView,
}

/// The fields that plugins decided; `None` keeps the default.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub struct StatusDecision {
    /// The description.
    pub motd: Option<Text>,
    /// The version text.
    pub version_name: Option<String>,
    /// The protocol number.
    pub protocol: Option<i32>,
    /// The online count.
    pub online: Option<u32>,
    /// The max count.
    pub max: Option<u32>,
    /// The hover list.
    pub sample: Option<Vec<SampleEntry>>,
    /// The icon, PNG bytes.
    pub favicon: Option<Vec<u8>>,
}

impl StatusView {
    /// The entry after the decisions: each decided field replaces its default.
    #[must_use]
    pub fn decided(mut self, d: StatusDecision) -> Self {
        if let Some(v) = d.motd {
            self.motd = v;
        }
        if let Some(v) = d.version_name {
            self.version_name = v;
        }
        if let Some(v) = d.protocol {
            self.protocol = v;
        }
        if let Some(v) = d.online {
            self.online = v;
        }
        if let Some(v) = d.max {
            self.max = v;
        }
        if let Some(v) = d.sample {
            self.sample = v;
        }
        if d.favicon.is_some() {
            self.favicon = d.favicon;
        }
        self
    }
}
