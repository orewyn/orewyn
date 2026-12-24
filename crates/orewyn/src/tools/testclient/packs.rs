//! Resource packs in play: what the client is shown and what it answers.

use uuid::Uuid;

use crate::protocol::generated::play::serverbound::ResourcePack;
use crate::protocol::generated::types::ResourcePackAction;
use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

/// What the instance says about a resource pack in play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackShown {
    /// A pack to load.
    Push {
        /// The pack's ID.
        id: Uuid,
        /// Where to get it.
        url: String,
        /// SHA-1 of the file.
        hash: String,
        /// Whether declining disconnects.
        required: bool,
        /// The plain text of the prompt, if any.
        prompt: Option<String>,
    },
    /// Remove this pack, or all.
    Pop(Option<Uuid>),
}

impl TestClient {
    /// Says what happened to the resource pack `id` that arrived in play.
    ///
    /// # Errors
    ///
    /// Fails if the connection fails.
    pub async fn answer_pack(
        &mut self,
        id: Uuid,
        action: ResourcePackAction,
    ) -> Result<(), ClientError> {
        self.send_packet(&ResourcePack { id, action }).await
    }
}
