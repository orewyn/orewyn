//! The profile the session service returns.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A verified player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The player's ID.
    pub id: Uuid,
    /// The player's name, as the client sent it.
    pub name: String,
    /// Properties such as the skin textures.
    pub properties: Vec<ProfileProperty>,
}

/// One profile property.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProfileProperty {
    /// The name, such as `textures`.
    pub name: String,
    /// The value.
    pub value: String,
    /// Mojang's signature of the value.
    #[serde(default)]
    pub signature: Option<String>,
}

#[derive(Deserialize)]
struct Response {
    id: Option<String>,
    #[serde(default)]
    properties: Vec<ProfileProperty>,
}

impl Profile {
    /// Reads a session service answer. Vanilla keeps the name the client
    /// sent, so this does too.
    pub(crate) fn from_json(name: &str, body: &str) -> Result<Self, String> {
        let r: Response = serde_json::from_str(body).map_err(|e| e.to_string())?;
        let id = r.id.ok_or("the answer has no id")?;
        Ok(Self {
            id: Uuid::parse_str(&id).map_err(|e| e.to_string())?,
            name: name.to_owned(),
            properties: r.properties,
        })
    }
}
