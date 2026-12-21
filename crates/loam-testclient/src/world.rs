//! What a client sees after the join: world changes and system messages.

use std::time::Duration;

use loam_protocol::generated::play::Clientbound;
use loam_protocol::generated::play::serverbound::{AcceptTeleportation, KeepAlive, PlayerLoaded};

use crate::client::TestClient;
use crate::error::ClientError;

/// Something the instance showed the client.
#[derive(Debug, Clone, PartialEq)]
pub enum Seen {
    /// A world change: `respawn`, the spawn position, and level chunks load start.
    Respawn {
        /// The dimension name.
        dimension: String,
        /// Where the client was put.
        position: (f64, f64, f64),
        /// Whether `level_chunks_load_start` followed.
        chunks_load_start: bool,
    },
    /// A system message, as plain text.
    Message(String),
    /// The instance disconnected the client.
    Disconnected(String),
    /// A teleport outside a world change: a setback. The client does not
    /// confirm it; call [`TestClient::confirm_teleport`].
    Teleport {
        /// The teleport ID.
        id: i32,
        /// The target.
        position: (f64, f64, f64),
        /// `(yaw, pitch)`.
        rotation: (f32, f32),
    },
    /// The game mode changed to this vanilla ID (0 survival to 3 spectator).
    GameMode(u8),
    /// The abilities packet.
    Abilities {
        /// May start flying.
        may_fly: bool,
        /// Flies now.
        flying: bool,
        /// Breaks blocks at once.
        instabuild: bool,
        /// The flying speed.
        fly_speed: f32,
    },
}

impl TestClient {
    /// Reads play packets until a world change, a system message or a
    /// disconnect, answering keep-alives. `None` when `time` runs out.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn next_seen(&mut self, time: Duration) -> Result<Option<Seen>, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        let mut pending: Option<Pending> = None;
        loop {
            let packet = match tokio::time::timeout_at(deadline, self.recv_play()).await {
                Err(_) => return Ok(None),
                Ok(p) => p?,
            };
            match packet {
                Clientbound::KeepAlive(k) => self.send_packet(&KeepAlive { id: k.id }).await?,
                Clientbound::SystemChat(m) => {
                    let text = m.content.plain_text().unwrap_or_default().to_owned();
                    return Ok(Some(Seen::Message(text)));
                }
                Clientbound::Disconnect(d) => {
                    let text = d.reason.plain_text().unwrap_or_default().to_owned();
                    return Ok(Some(Seen::Disconnected(text)));
                }
                Clientbound::Respawn(r) => {
                    pending = Some((r.spawn.dimension.to_string(), None, false));
                }
                Clientbound::PlayerPosition(p) if pending.is_some() => {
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
                    if let Some(w) = pending.as_mut() {
                        w.1 = Some((pos.x, pos.y, pos.z));
                    }
                }
                Clientbound::PlayerPosition(p) => {
                    let pos = &p.change.position;
                    return Ok(Some(Seen::Teleport {
                        id: p.id.0,
                        position: (pos.x, pos.y, pos.z),
                        rotation: (p.change.y_rot, p.change.x_rot),
                    }));
                }
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a game mode ID"
                )]
                Clientbound::GameEvent(e) if e.event == 3 => {
                    return Ok(Some(Seen::GameMode(e.param as u8)));
                }
                Clientbound::PlayerAbilities(a) => {
                    return Ok(Some(Seen::Abilities {
                        may_fly: a.flags.can_fly,
                        flying: a.flags.flying,
                        instabuild: a.flags.instabuild,
                        fly_speed: a.flying_speed,
                    }));
                }
                Clientbound::GameEvent(e) if e.event == 13 && pending.is_some() => {
                    if let Some((dimension, Some(position), _)) = pending.take() {
                        return Ok(Some(Seen::Respawn {
                            dimension,
                            position,
                            chunks_load_start: true,
                        }));
                    }
                }
                _ => {}
            }
        }
    }

    /// Confirms a teleport, as a vanilla client does once it moved there.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn confirm_teleport(
        &mut self,
        id: i32,
        (x, y, z): (f64, f64, f64),
    ) -> Result<(), ClientError> {
        self.send_packet(&AcceptTeleportation {
            id: loam_protocol::VarInt(id),
            x,
            y,
            z,
            y_rot: 0.0,
            x_rot: 0.0,
        })
        .await
    }

    /// Tells the instance that the player starts or stops flying.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn set_flying(&mut self, flying: bool) -> Result<(), ClientError> {
        let flags = if flying { 2 } else { 0 };
        self.send_packet(&loam_protocol::generated::play::serverbound::PlayerAbilities { flags })
            .await
    }

    /// Every thing seen within `time`, in order.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn seen_for(&mut self, time: Duration) -> Result<Vec<Seen>, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        let mut out = Vec::new();
        while let Some(left) = deadline.checked_duration_since(tokio::time::Instant::now()) {
            match self.next_seen(left).await? {
                Some(s) => out.push(s),
                None => break,
            }
        }
        Ok(out)
    }
}

/// A respawn being read: the world, the position once seen, and the spawn flag.
type Pending = (String, Option<(f64, f64, f64)>, bool);
