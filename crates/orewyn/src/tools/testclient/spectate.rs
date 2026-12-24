//! What a spectator's client sends to view through an entity and to go to one.

use crate::protocol::generated::play::serverbound::{SpectatorAction, TeleportToEntity};
use crate::protocol::{Uuid, VarInt};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

impl TestClient {
    /// Clicks the entity with this ID as a spectator, to view through it.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn spectate(&mut self, id: i32) -> Result<(), ClientError> {
        let entity = VarInt(id.saturating_add(1));
        self.send_packet(&SpectatorAction { entity }).await
    }

    /// Picks an entity in the spectator menu, to go to it.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn teleport_to_entity(&mut self, target: Uuid) -> Result<(), ClientError> {
        self.send_packet(&TeleportToEntity { target }).await
    }
}
