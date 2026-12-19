//! The client side of the play state: joining and keep-alives.

use std::time::Duration;

use loam_protocol::generated::play::Clientbound;
use loam_protocol::generated::play::serverbound::{AcceptTeleportation, KeepAlive, PlayerLoaded};
use loam_protocol::generated::types::GameType;
use loam_protocol::{DecodeErrorKind, Nbt};

use crate::client::TestClient;
use crate::error::ClientError;

/// What the client saw when it joined the world.
#[derive(Debug, Clone, PartialEq)]
pub struct Joined {
    /// The player's entity ID.
    pub entity_id: i32,
    /// The game mode.
    pub game_type: GameType,
    /// The dimension.
    pub dimension: String,
    /// Whether `level_chunks_load_start` arrived.
    pub chunks_load_start: bool,
    /// The position the player was moved to.
    pub position: (f64, f64, f64),
}

/// How a keep-alive run ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeptAlive {
    /// The time ran out with the connection open; the count of keep-alives seen.
    Open(u32),
    /// The instance disconnected with this translation key or text.
    Disconnected(String),
}

impl TestClient {
    /// Reads the packets of joining until `player_position`, answers it,
    /// and says the world is loaded.
    ///
    /// # Errors
    ///
    /// Fails on a timeout, a closed connection or a bad packet.
    pub async fn join(&mut self) -> Result<Joined, ClientError> {
        let mut joined = None;
        let mut chunks_load_start = false;
        loop {
            match self.recv_play().await? {
                Some(Clientbound::Login(l)) => {
                    joined = Some((
                        l.player_id,
                        l.spawn.game_type,
                        l.spawn.dimension.to_string(),
                    ));
                }
                Some(Clientbound::GameEvent(e)) if e.event == 13 => chunks_load_start = true,
                Some(Clientbound::PlayerPosition(p)) => {
                    let pos = &p.change.position;
                    self.send_packet(&AcceptTeleportation {
                        id: p.id,
                        x: pos.x,
                        y: pos.y,
                        z: pos.z,
                        y_rot: p.change.y_rot,
                        x_rot: p.change.x_rot,
                    })
                    .await?;
                    self.send_packet(&PlayerLoaded).await?;
                    let (entity_id, game_type, dimension) = joined
                        .ok_or_else(|| ClientError::Unexpected("position before login".into()))?;
                    return Ok(Joined {
                        entity_id,
                        game_type,
                        dimension,
                        chunks_load_start,
                        position: (pos.x, pos.y, pos.z),
                    });
                }
                _ => {}
            }
        }
    }

    /// Reads play packets for `time`, answering keep-alives if `answer`.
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
            let packet = match tokio::time::timeout_at(deadline, self.recv_play()).await {
                Err(_) => return Ok(KeptAlive::Open(seen)),
                Ok(p) => p?,
            };
            match packet {
                Some(Clientbound::KeepAlive(k)) => {
                    seen += 1;
                    if answer {
                        self.send_packet(&KeepAlive { id: k.id }).await?;
                    }
                }
                Some(Clientbound::Disconnect(d)) => {
                    let reason = match d.reason.as_nbt() {
                        Nbt::Compound(c) => {
                            c.get("translate").and_then(Nbt::as_str).map(str::to_owned)
                        }
                        _ => None,
                    };
                    return Ok(KeptAlive::Disconnected(
                        reason
                            .or_else(|| d.reason.plain_text().map(str::to_owned))
                            .unwrap_or_default(),
                    ));
                }
                _ => {}
            }
        }
    }

    /// The next play packet, or `None` for one the play schema does not list yet.
    async fn recv_play(&mut self) -> Result<Option<Clientbound>, ClientError> {
        match self.recv_packet("a play packet", Clientbound::decode).await {
            Ok(p) => Ok(Some(p)),
            Err(ClientError::Decode(e))
                if matches!(e.kind(), DecodeErrorKind::UnknownPacket { .. }) =>
            {
                Ok(None)
            }
            Err(e) => Err(e),
        }
    }
}
