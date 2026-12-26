//! What a proxy needs to show a player of another proxy
//! ([ADR-0402](../../../../../../docs/adr/ADR-0402-players-of-other-proxies.md)).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::net::auth::session::ProfileProperty;

/// One stay of a player, as other proxies show it. It has no entity ID: each
/// proxy numbers the entities of its own clients.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerCard {
    /// Names the stay among all of the game instance, so that the end of an
    /// earlier stay forgets nothing of a later one.
    pub stay: u64,
    /// Who.
    pub uuid: Uuid,
    /// Their name.
    pub name: String,
    /// The profile properties, such as the skin textures.
    pub properties: Vec<ProfileProperty>,
    /// The visible skin parts.
    pub skin_parts: u8,
}
