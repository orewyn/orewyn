//! A client that only stays connected.

use std::time::Duration;

use super::reason_of;
use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::KeepAlive;
use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

/// How a keep-alive run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeptAlive {
    /// The time ran out with the connection open; the count of keep-alives seen.
    Open(u32),
    /// The instance disconnected with this translation key or text.
    Disconnected(String),
}

impl TestClient {
    /// Reads play packets for `time`, answering keep-alives if `answer`,
    /// and chunk batches as a vanilla client does.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn keep_alive_for(
        &mut self,
        time: Duration,
        answer: bool,
    ) -> Result<KeptAlive, ClientError> {
        let mut seen = 0;
        let deadline = tokio::time::Instant::now() + time;
        loop {
            let Some(packet) = self.recv_play_by(deadline).await? else {
                return Ok(KeptAlive::Open(seen));
            };
            match packet {
                Clientbound::KeepAlive(k) => {
                    seen += 1;
                    if answer {
                        // A closing instance no longer reads; its reason is still to be read.
                        let _ = self.send_packet(&KeepAlive { id: k.id }).await;
                    }
                }
                Clientbound::Disconnect(d) => {
                    return Ok(KeptAlive::Disconnected(
                        reason_of(&d.reason).unwrap_or_default(),
                    ));
                }
                _ => {}
            }
        }
    }
}
