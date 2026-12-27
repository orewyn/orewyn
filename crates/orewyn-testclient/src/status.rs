//! The server list ping.

use crate::protocol::generated::status::Clientbound;
use crate::protocol::generated::status::serverbound::{PingRequest, StatusRequest};
use crate::protocol::generated::types::Intent;
use serde_json::Value;

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

impl TestClient {
    /// Sends the status handshake and request, and returns the status JSON.
    ///
    /// # Errors
    ///
    /// Fails if the instance does not answer with a status response.
    pub async fn status(&mut self) -> Result<Value, ClientError> {
        self.handshake(Intent::Status).await?;
        self.send_packet(&StatusRequest).await?;
        match self
            .recv_packet("a status response", Clientbound::decode)
            .await?
        {
            Clientbound::StatusResponse(r) => Ok(r.status.value()),
            other @ Clientbound::PongResponse(_) => {
                Err(ClientError::Unexpected(other.name().to_owned()))
            }
        }
    }

    /// Sends a ping in the status state and returns the time echoed back.
    ///
    /// # Errors
    ///
    /// Fails if the instance does not answer with a pong.
    pub async fn ping(&mut self, time: i64) -> Result<i64, ClientError> {
        self.send_packet(&PingRequest { time }).await?;
        match self.recv_packet("a pong", Clientbound::decode).await? {
            Clientbound::PongResponse(p) => Ok(p.time),
            other @ Clientbound::StatusResponse(_) => {
                Err(ClientError::Unexpected(other.name().to_owned()))
            }
        }
    }
}
