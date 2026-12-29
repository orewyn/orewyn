//! What the edge knows about signed chat
//! ([ADR-2622](../../../../docs/adr/ADR-2622-signed-chat-is-relayed.md)).

use std::sync::Arc;

use crate::net::auth::session::ServiceKeys;

use super::{Auth, EdgeContext};
use crate::model::RegistrySync;

/// The checks of signed chat.
#[derive(Debug, Clone)]
pub struct ChatSigning {
    /// Whether a player without a valid session cannot chat.
    pub require: bool,
    /// The keys that Mojang signs session keys with.
    pub keys: ServiceKeys,
}

impl EdgeContext {
    /// Whether a player without a chat session is refused, which the join
    /// packet and the server list say. As in vanilla, only while Mojang's
    /// keys are there to check a session with.
    pub(crate) fn enforces_secure_chat(&self) -> bool {
        self.session_keys().is_some_and(|keys| !keys.is_empty())
            && self.settings.chat.as_ref().is_some_and(|c| c.require)
    }

    /// The keys to check a chat session with: none where players are not
    /// checked or chat is not signed.
    pub(crate) fn session_keys(&self) -> Option<Arc<[Vec<u8>]>> {
        let checked = !matches!(self.auth, Auth::Offline);
        let chat = self.settings.chat.as_ref().filter(|_| checked)?;
        Some(chat.keys.current())
    }
}

/// The ID of the vanilla chat type, which a data pack can change.
pub(super) fn chat_type(registries: &RegistrySync) -> i32 {
    let entries = registries
        .registries
        .iter()
        .find(|(name, _)| name == "minecraft:chat_type");
    let at = entries.and_then(|(_, names)| names.iter().position(|n| n == "minecraft:chat"));
    at.and_then(|at| i32::try_from(at).ok()).unwrap_or(0)
}
