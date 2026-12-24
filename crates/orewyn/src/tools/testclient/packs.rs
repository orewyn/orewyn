//! The answers to resource packs in play.

use uuid::Uuid;

use crate::protocol::generated::play::serverbound::ResourcePack;
use crate::protocol::generated::types::ResourcePackAction;
use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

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
