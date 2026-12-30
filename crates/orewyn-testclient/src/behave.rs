//! Neutral methods for scripted behaviours: join, pump, send and ping.
//! The swarm of the tests drives simulated players with these and never names
//! a packet type.

use orewyn_model::clock::{Clock as _, SystemClock};
use std::time::{Duration, Instant};

use crate::net::NetError;
use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::{
    ClientTickEnd, KeepAlive, MovePlayerPos, MovePlayerPosRot, MovePlayerRot,
};
use crate::protocol::generated::types::{ContainerInput, MoveFlags};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;
use crate::tools::testclient::login::LoginOutcome;
use crate::tools::testclient::play::reason_of;

/// What a run of [`TestClient::pump_play`] saw.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pumped {
    /// Packets received.
    pub packets: u32,
    /// Keep-alives answered.
    pub keep_alives: u32,
    /// Whether the connection ended.
    pub closed: bool,
    /// Times the server moved the player: a correction of its own position.
    pub teleports: u32,
    /// The reason of a disconnect packet, if one arrived.
    pub reason: Option<String>,
}

/// The names `send_named` knows.
pub const SEND_NAMES: [&str; 7] = [
    "client-tick-end",
    "move-pos",
    "move-pos-rot",
    "move-rot",
    "stale-keep-alive",
    "inventory-click",
    "chat",
];

impl TestClient {
    /// Logs in offline as `name`, configures and joins. The result is a
    /// client in play.
    ///
    /// # Errors
    ///
    /// Fails if the instance refuses the login or the connection fails.
    pub async fn join_offline(&mut self, name: &str) -> Result<(), ClientError> {
        match self.login(name, |_, _| {}).await? {
            LoginOutcome::Finished(_) => {}
            LoginOutcome::Disconnected(why) => {
                return Err(ClientError::Unexpected(format!("login refused: {why}")));
            }
        }
        if let Some(why) = self.configure(None).await?.disconnected {
            return Err(ClientError::Unexpected(format!("configuration: {why}")));
        }
        self.join().await.map(|_| ())
    }

    /// Reads play packets until `deadline`, answering keep-alives and chunk
    /// batches. A closed connection ends the run without an error.
    ///
    /// # Errors
    ///
    /// Fails on a bad packet or a failed codec check.
    pub async fn pump_play(&mut self, deadline: Instant) -> Result<Pumped, ClientError> {
        let mut seen = Pumped::default();
        loop {
            let at = tokio::time::Instant::from_std(deadline);
            let packet = match self.recv_play_by(at).await {
                Err(ClientError::Net(NetError::Closed)) => {
                    seen.closed = true;
                    return Ok(seen);
                }
                p => match p? {
                    Some(p) => p,
                    None => return Ok(seen),
                },
            };
            seen.packets += 1;
            match packet {
                Clientbound::KeepAlive(k) => {
                    seen.keep_alives += 1;
                    self.send_packet(&KeepAlive { id: k.id }).await?;
                }
                Clientbound::PlayerPosition(_) => seen.teleports += 1,
                Clientbound::Disconnect(d) => {
                    seen.reason = reason_of(&d.reason);
                    seen.closed = true;
                    return Ok(seen);
                }
                _ => {}
            }
        }
    }

    /// Sends several serverbound packets of one kind in one write, so that they arrive
    /// together.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn send_together<P>(&mut self, packets: &[P]) -> Result<(), ClientError>
    where
        P: crate::protocol::Packet<DirectionMarker = crate::protocol::marker::Serverbound>,
    {
        for packet in packets {
            let mut payload = Vec::new();
            crate::protocol::write_varint(&mut payload, P::ID);
            packet.encode(&mut payload);
            self.conn.queue_frame(&payload);
        }
        Ok(self.conn.flush().await?)
    }

    /// Tells the instance that the player stands at `(x, y, z)`.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn move_to(&mut self, x: f64, y: f64, z: f64) -> Result<(), ClientError> {
        let flags = MoveFlags {
            on_ground: true,
            horizontal_collision: false,
        };
        self.entities.own = (x, y, z);
        self.send_packet(&MovePlayerPos { x, y, z, flags }).await
    }

    /// [`Self::move_to`] for a player that does not stand on anything.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn move_in_air(&mut self, x: f64, y: f64, z: f64) -> Result<(), ClientError> {
        let flags = MoveFlags {
            on_ground: false,
            horizontal_collision: false,
        };
        self.entities.own = (x, y, z);
        self.send_packet(&MovePlayerPos { x, y, z, flags }).await
    }

    /// Tells the instance that the player looks along `(yaw, pitch)`.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn look(&mut self, y_rot: f32, x_rot: f32) -> Result<(), ClientError> {
        let flags = MoveFlags {
            on_ground: true,
            horizontal_collision: false,
        };
        self.send_packet(&MovePlayerRot {
            y_rot,
            x_rot,
            flags,
        })
        .await
    }

    /// Sends the serverbound play packet `name` (one of [`SEND_NAMES`]) with
    /// field values taken from `seed`.
    ///
    /// # Errors
    ///
    /// Fails if the name is unknown or the write fails.
    pub async fn send_named(&mut self, name: &str, seed: u64) -> Result<(), ClientError> {
        let flags = MoveFlags {
            on_ground: seed & 1 == 1,
            horizontal_collision: false,
        };
        let f = |shift: u32| f64::from(u32::try_from((seed >> shift) & 0xffff).unwrap_or(0)) / 64.0;
        match name {
            "client-tick-end" => self.send_packet(&ClientTickEnd).await,
            "move-pos" => {
                let (x, y, z) = (f(0), f(16) + 64.0, f(32));
                self.send_packet(&MovePlayerPos { x, y, z, flags }).await
            }
            "move-pos-rot" => {
                let (x, y, z) = (f(0), f(16) + 64.0, f(32));
                let rot = angle(seed >> 48);
                self.send_packet(&MovePlayerPosRot {
                    x,
                    y,
                    z,
                    y_rot: rot,
                    x_rot: rot / 8.0,
                    flags,
                })
                .await
            }
            "move-rot" => {
                let rot = angle(seed);
                self.send_packet(&MovePlayerRot {
                    y_rot: rot,
                    x_rot: rot / 8.0,
                    flags,
                })
                .await
            }
            "stale-keep-alive" => {
                let id = i64::try_from(seed >> 1).unwrap_or(0);
                self.send_packet(&KeepAlive { id }).await
            }
            "chat" => self.say("hello from the swarm").await,
            "inventory-click" => {
                // A left click on a slot of the main inventory or hotbar.
                let slot = 9 + i16::try_from(seed % 36).unwrap_or(0);
                self.click(0, slot, 0, ContainerInput::Pickup).await
            }
            other => Err(ClientError::Unexpected(format!("unknown packet {other:?}"))),
        }
    }

    /// Asks for the status and pings, on this connection. Returns how long
    /// the status answer took and how long the pong took.
    ///
    /// # Errors
    ///
    /// Fails if the instance does not answer.
    pub async fn status_and_ping(&mut self) -> Result<(Duration, Duration), ClientError> {
        let start = SystemClock.now();
        self.status().await?;
        let status = SystemClock.since(start);
        let pong_start = SystemClock.now();
        self.ping(0).await?;
        Ok((status, SystemClock.since(pong_start)))
    }
}

/// An angle in degrees from the low bits of `seed`.
fn angle(seed: u64) -> f32 {
    f32::from(u16::try_from(seed & 0xffff).unwrap_or(0)) / 64.0
}
