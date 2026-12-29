//! The client side of the play state: joining and keep-alives.

use std::time::Duration;

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::clientbound::PlayerPosition;
use crate::protocol::generated::play::serverbound::{
    AcceptTeleportation, ConfigurationAcknowledged, KeepAlive, PlayerLoaded,
};
use crate::protocol::generated::types::GameType;
use crate::protocol::{Nbt, TextComponent};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::configuration::Configured;
use crate::tools::testclient::error::ClientError;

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
    /// The game mode of the player's own tab-list entry when
    /// `level_chunks_load_start` arrived. The vanilla client reads its game
    /// mode from there, and leaves the loading screen at once only as a
    /// spectator.
    pub own_mode_at_load_start: Option<GameType>,
    /// The position the player was moved to.
    pub position: (f64, f64, f64),
    /// The `(yaw, pitch)` that the player was turned to.
    pub rotation: (f32, f32),
    /// Whether the join packet shows a hardcore world.
    pub hardcore: bool,
    /// Whether the join packet says that chat must be signed.
    pub enforces_secure_chat: bool,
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
        let mut own_mode = None;
        let mut own_mode_at_load_start = None;
        loop {
            match self.recv_play().await? {
                Clientbound::Login(l) => {
                    joined = Some((
                        l.player_id,
                        l.spawn.game_type,
                        l.spawn.dimension.to_string(),
                        l.hardcore,
                        l.enforces_secure_chat,
                    ));
                }
                Clientbound::GameEvent(e) if e.event == 13 => {
                    chunks_load_start = true;
                    own_mode_at_load_start = own_mode;
                }
                Clientbound::PlayerInfoUpdate(u) => {
                    let own = u
                        .entries
                        .items()
                        .iter()
                        .filter(|e| Some(e.profile_id) == self.profile_id);
                    if let Some(mode) = own.filter_map(|e| e.game_mode).next_back() {
                        own_mode = Some(mode);
                    }
                }
                Clientbound::PlayerPosition(p) => {
                    self.accept_position(&p).await?;
                    let pos = &p.change.position;
                    let (entity_id, game_type, dimension, hardcore, enforces_secure_chat) = joined
                        .ok_or_else(|| ClientError::Unexpected("position before login".into()))?;
                    return Ok(Joined {
                        entity_id,
                        game_type,
                        dimension,
                        chunks_load_start,
                        own_mode_at_load_start,
                        position: (pos.x, pos.y, pos.z),
                        rotation: (p.change.y_rot, p.change.x_rot),
                        hardcore,
                        enforces_secure_chat,
                    });
                }
                _ => {}
            }
        }
    }

    /// Follows `start_configuration`, which [`Seen::Reconfigure`] reports:
    /// acknowledges it, runs configuration and joins again.
    ///
    /// # Errors
    ///
    /// Fails on a timeout, a closed connection, a bad packet or a disconnect.
    pub async fn reconfigure(&mut self) -> Result<Joined, ClientError> {
        Ok(self.reconfigure_seeing().await?.1)
    }

    /// As [`Self::reconfigure`], and also gives what configuration sent.
    ///
    /// # Errors
    ///
    /// As `reconfigure`.
    pub async fn reconfigure_seeing(&mut self) -> Result<(Configured, Joined), ClientError> {
        self.send_packet(&ConfigurationAcknowledged).await?;
        self.state = crate::protocol::State::Configuration;
        let mut seen = Configured::default();
        self.read_configuration(None, &mut seen).await?;
        if let Some(reason) = seen.disconnected.take() {
            return Err(ClientError::Unexpected(reason));
        }
        let joined = self.join().await?;
        Ok((seen, joined))
    }

    /// Accepts the position that the instance moved the player to, and says that the world
    /// is loaded.
    pub(crate) async fn accept_position(&mut self, p: &PlayerPosition) -> Result<(), ClientError> {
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
        self.send_packet(&PlayerLoaded).await
    }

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

    /// The next play packet, with what it says kept track of and answered.
    ///
    /// # Errors
    ///
    /// A lost connection, or a packet that does not decode or breaks the protocol.
    pub async fn recv_play(&mut self) -> Result<Clientbound, ClientError> {
        let p = self
            .recv_packet("a play packet", Clientbound::decode)
            .await?;
        self.take(p).await
    }

    /// The next play packet, or `None` if none arrives by `deadline`. Wait with
    /// this, never with a timeout around [`TestClient::recv_play`]: that one also
    /// writes answers, and a dropped write ends the connection.
    pub(crate) async fn recv_play_by(
        &mut self,
        deadline: tokio::time::Instant,
    ) -> Result<Option<Clientbound>, ClientError> {
        // Not bound to a local first: the future of the read would be held twice,
        // which makes every wait of a test a large future.
        let Ok(p) = tokio::time::timeout_at(
            deadline,
            self.recv_packet("a play packet", Clientbound::decode),
        )
        .await
        else {
            return Ok(None);
        };
        self.take(p?).await.map(Some)
    }

    /// The next play packet by `deadline` that is no keep-alive; those are answered.
    pub(crate) async fn next_play_by(
        &mut self,
        deadline: tokio::time::Instant,
    ) -> Result<Option<Clientbound>, ClientError> {
        loop {
            match self.recv_play_by(deadline).await? {
                Some(Clientbound::KeepAlive(k)) => {
                    self.send_packet(&KeepAlive { id: k.id }).await?;
                }
                packet => return Ok(packet),
            }
        }
    }

    /// Does what a vanilla client does on its own with a packet that arrived.
    async fn take(&mut self, p: Clientbound) -> Result<Clientbound, ClientError> {
        self.entities.follow(&p);
        self.observe(&p).await?;
        self.follow_chat(&p).await?;
        Ok(p)
    }
}

/// The translation key of a disconnect reason, or else its plain text.
pub(crate) fn reason_of(reason: &TextComponent) -> Option<String> {
    let key = match reason.as_nbt() {
        Nbt::Compound(c) => c.get("translate").and_then(Nbt::as_str).map(str::to_owned),
        _ => None,
    };
    key.or_else(|| reason.plain_text().map(str::to_owned))
}
