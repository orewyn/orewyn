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
    name: Option<String>,
    #[serde(default)]
    properties: Vec<ProfileProperty>,
}

impl Profile {
    /// Reads a session service answer. Vanilla keeps the name the client
    /// sent, so this does too.
    pub(crate) fn from_json(name: &str, body: &str) -> Result<Self, String> {
        Self::read(Some(name), body)
    }

    /// Reads an answer that must hold the name itself.
    pub(crate) fn named_from_json(body: &str) -> Result<Self, String> {
        Self::read(None, body)
    }

    fn read(name: Option<&str>, body: &str) -> Result<Self, String> {
        let r: Response = serde_json::from_str(body).map_err(|e| e.to_string())?;
        let id = r.id.ok_or("the answer has no id")?;
        let name = name.map(str::to_owned).or(r.name);
        Ok(Self {
            id: Uuid::parse_str(&id).map_err(|e| e.to_string())?,
            name: name.ok_or("the answer has no name")?,
            properties: r.properties,
        })
    }
}
