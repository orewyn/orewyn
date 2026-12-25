//! What a client sees of others.

mod packet;
mod tab;

use crate::tools::testclient::seen::Seen;
use std::time::Duration;

use crate::protocol::Uuid;
use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::KeepAlive;
use crate::protocol::generated::types::EntityDataValue;

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

/// Something the instance showed about another player.
#[derive(Debug, Clone, PartialEq)]
pub enum Other {
    /// The tab list gained a player, or its entry changed.
    Listed {
        /// Who.
        uuid: Uuid,
        /// The name, when the entry is new.
        name: Option<String>,
        /// 0 survival to 3 spectator.
        mode: Option<u8>,
        /// Whether the entry shows in the list, when the update says so.
        listed: Option<bool>,
        /// The name shown in place of the player's own, when the update says so;
        /// `Some(None)` is the player's own.
        display: Option<Option<String>>,
        /// The place in the list, when the update says so.
        order: Option<i32>,
        /// The skin of a new entry: its value and signature.
        skin: Option<(String, Option<String>)>,
    },
    /// The header and footer of the tab list.
    Header {
        /// Above the list.
        header: String,
        /// Below the list.
        footer: String,
    },
    /// Players left the tab list.
    Unlisted(Vec<Uuid>),
    /// A player appeared.
    Spawned {
        /// The entity ID.
        id: i32,
        /// Who.
        uuid: Uuid,
        /// Where.
        position: (f64, f64, f64),
        /// The entity type ID.
        kind: i32,
        /// Type-specific data, such as the state of a falling block.
        data: i32,
    },
    /// An entity moved.
    Moved {
        /// The entity ID.
        id: i32,
        /// Where.
        position: (f64, f64, f64),
        /// `(yaw, pitch)`.
        rotation: (f32, f32),
    },
    /// A player's flags or pose changed: the shared flags and the pose number.
    Posed {
        /// The entity ID.
        id: i32,
        /// 2 sneaking, 8 sprinting, 16 swimming, -128 gliding.
        flags: i8,
        /// The vanilla pose number: 0 standing, 1 fall flying, 3 swimming, 5 crouching.
        pose: u8,
    },
    /// Values of the data of an entity that is no player.
    Described {
        /// The entity ID.
        id: i32,
        /// Each value with its index.
        values: Vec<(u8, EntityDataValue)>,
    },
    /// The base values of attributes of an entity that is no player: each attribute's
    /// registry ID and value.
    Attributed {
        /// The entity ID.
        id: i32,
        /// The attributes.
        values: Vec<(i32, f64)>,
    },
    /// Equipment by slot, 0 main hand to 5 head: the item's registry ID, or `None` when empty.
    Equipped {
        /// The entity ID.
        id: i32,
        /// The slots.
        slots: Vec<(u8, Option<i32>)>,
    },
    /// An entity swung an arm.
    Swung {
        /// The entity ID.
        id: i32,
        /// Whether it was the off hand.
        off_hand: bool,
    },
    /// An entity turned its head: the entity ID and the yaw.
    HeadTurned(i32, f32),
    /// An entity was hurt: it flashes.
    Damaged(i32),
    /// The cracks of a block that an entity mines.
    Cracked {
        /// The entity ID.
        id: i32,
        /// The block.
        block: [i32; 3],
        /// 0 to 9, or a higher number that takes them away.
        stage: u8,
    },
    /// A team changed, as [`TestClient::seen_for`] would tell it too.
    Teamed(Box<Seen>),
    /// Entities went away.
    Removed(Vec<i32>),
    /// An entity showed what it does by itself, such as a TNT minecart that was lit: the
    /// entity ID and the number of the entity event.
    Signalled(i32, i8),
    /// An entity took a velocity, in blocks per tick.
    Velocity {
        /// The entity ID.
        id: i32,
        /// The velocity.
        velocity: (f64, f64, f64),
    },
    /// Something exploded.
    Exploded {
        /// Where.
        center: (f64, f64, f64),
        /// Its strength.
        radius: f32,
        /// How many blocks it took.
        blocks: i32,
    },
    /// The client's own entity was pushed: what is added to its velocity.
    Pushed((f64, f64, f64)),
    /// A leash from `source` to its holder; a `dest` of 0 takes it off.
    Linked {
        /// The entity on the leash.
        source: i32,
        /// The holder.
        dest: i32,
    },
    /// Who rides an entity now.
    Passengers {
        /// The entity that is ridden.
        vehicle: i32,
        /// Its riders, in seat order.
        riders: Vec<i32>,
    },
    /// The instance put the client's vehicle somewhere else than the client said.
    VehicleMoved((f64, f64, f64)),
}

impl TestClient {
    /// Everything about others that arrives within `time`, in order.
    /// Keep-alives are answered; other packets are dropped.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn others_for(&mut self, time: Duration) -> Result<Vec<Other>, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        let mut out = Vec::new();
        loop {
            let packet = match tokio::time::timeout_at(deadline, self.recv_play()).await {
                Err(_) => return Ok(out),
                Ok(p) => p?,
            };
            if let Clientbound::KeepAlive(k) = packet {
                self.send_packet(&KeepAlive { id: k.id }).await?;
            } else if let Some(o) = self
                .placed
                .follow(&packet)
                .or_else(|| packet::other(&packet))
            {
                out.push(o);
            }
        }
    }
}
