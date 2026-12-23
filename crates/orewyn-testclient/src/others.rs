//! What a client sees of others, and what it says about its own body.

use std::time::Duration;

use orewyn_protocol::generated::play::Clientbound;
use orewyn_protocol::generated::play::serverbound::{KeepAlive, PlayerCommand, PlayerInput};
use orewyn_protocol::generated::types::{
    EntityDataValue, InteractionHand, ItemStack, PlayerCommandKind, PlayerInputFlags, PositionPath,
};
use orewyn_protocol::{Uuid, VarInt};

use crate::client::TestClient;
use crate::error::ClientError;

/// Something the instance showed about another player.
#[derive(Debug, Clone, PartialEq)]
pub enum Other {
    /// The tab list gained a player, or a game mode changed: the name (for a
    /// new entry) and the vanilla game mode ID.
    Listed {
        /// Who.
        uuid: Uuid,
        /// The name, when the entry is new.
        name: Option<String>,
        /// 0 survival to 3 spectator.
        mode: Option<u8>,
        /// Whether the entry shows in the list, when the update says so.
        listed: Option<bool>,
        /// The skin of a new entry: its value and signature.
        skin: Option<(String, Option<String>)>,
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
    /// What an entity holds and wears: by equipment slot, 0 main hand to 5 head, the item's
    /// registry ID, or `None` for an empty slot.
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
    /// The cracks of a block that an entity mines.
    Cracked {
        /// The entity ID.
        id: i32,
        /// The block.
        block: [i32; 3],
        /// 0 to 9, or a higher number that takes them away.
        stage: u8,
    },
    /// Entities went away.
    Removed(Vec<i32>),
    /// An entity took a velocity, in blocks per tick.
    Velocity {
        /// The entity ID.
        id: i32,
        /// The velocity.
        velocity: (f64, f64, f64),
    },
    /// Who rides an entity now.
    Passengers {
        /// The entity that is ridden.
        vehicle: i32,
        /// Its riders, in seat order.
        riders: Vec<i32>,
    },
}

fn other(packet: &Clientbound) -> Option<Other> {
    Some(match packet {
        Clientbound::PlayerInfoUpdate(u) => {
            let e = u.entries.items().first()?;
            Other::Listed {
                uuid: e.profile_id,
                name: e.add_player.as_ref().map(|a| a.name.as_str().to_owned()),
                mode: e.game_mode.map(|m| m as u8),
                listed: e.listed,
                skin: e.add_player.as_ref().and_then(|a| {
                    let textures = a
                        .properties
                        .iter()
                        .find(|p| p.name.as_str() == "textures")?;
                    let signature = textures.signature.as_ref();
                    Some((
                        textures.value.as_str().to_owned(),
                        signature.map(|s| s.as_str().to_owned()),
                    ))
                }),
            }
        }
        Clientbound::PlayerInfoRemove(r) => Other::Unlisted(r.profile_ids.to_vec()),
        Clientbound::AddEntity(a) => Other::Spawned {
            id: a.id.0,
            uuid: a.uuid,
            position: (a.x, a.y, a.z),
            kind: a.entity_type.0,
            data: a.data.0,
        },
        Clientbound::EntityPositionSync(s) => {
            let PositionPath::Linear { end } = &s.position else {
                return None;
            };
            Other::Moved {
                id: s.id.0,
                position: (end.x, end.y, end.z),
                rotation: (s.y_rot, s.x_rot),
            }
        }
        Clientbound::SetEntityData(d) => {
            let (mut flags, mut pose) = (0, 0);
            for (index, value) in d.values.items() {
                match value {
                    EntityDataValue::Byte { value } if *index == 0 => flags = *value,
                    EntityDataValue::Pose { value } => pose = *value as u8,
                    _ => {}
                }
            }
            Other::Posed {
                id: d.id.0,
                flags,
                pose,
            }
        }
        Clientbound::RemoveEntities(r) => {
            Other::Removed(r.entity_ids.iter().map(|v| v.0).collect())
        }
        Clientbound::SetEntityMotion(m) => Other::Velocity {
            id: m.id.0,
            velocity: m.movement.to_xyz(),
        },
        Clientbound::SetPassengers(p) => Other::Passengers {
            vehicle: p.vehicle.0,
            riders: p.passengers.iter().map(|v| v.0).collect(),
        },
        Clientbound::SetEquipment(e) => {
            let item = |stack: &ItemStack| match stack {
                ItemStack::Stack { item, .. } => Some(item.0),
                ItemStack::Empty | _ => None,
            };
            let slots = e.slots.items().iter();
            Other::Equipped {
                id: e.entity.0,
                slots: slots.map(|(slot, stack)| (*slot, item(stack))).collect(),
            }
        }
        Clientbound::SwingAnimation(s) => Other::Swung {
            id: s.entity.0,
            off_hand: s.hand == InteractionHand::OffHand,
        },
        Clientbound::BlockDestruction(d) => Other::Cracked {
            id: d.id.0,
            block: [d.pos.x(), d.pos.y(), d.pos.z()],
            stage: d.progress,
        },
        _ => return None,
    })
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
            } else if let Some(o) = self.placed.follow(&packet).or_else(|| other(&packet)) {
                out.push(o);
            }
        }
    }

    /// Holds or releases the sneak key.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn sneak(&mut self, on: bool) -> Result<(), ClientError> {
        let input = PlayerInputFlags {
            forward: false,
            backward: false,
            left: false,
            right: false,
            jump: false,
            shift: on,
            sprint: false,
        };
        self.send_packet(&PlayerInput { input }).await
    }

    /// Starts or stops sprinting.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn sprint(&mut self, on: bool) -> Result<(), ClientError> {
        let action = if on {
            PlayerCommandKind::StartSprinting
        } else {
            PlayerCommandKind::StopSprinting
        };
        self.player_command(action).await
    }

    /// Starts gliding with an elytra.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection.
    pub async fn glide(&mut self) -> Result<(), ClientError> {
        self.player_command(PlayerCommandKind::StartFallFlying)
            .await
    }

    async fn player_command(&mut self, action: PlayerCommandKind) -> Result<(), ClientError> {
        self.send_packet(&PlayerCommand {
            entity: VarInt(0),
            action,
            data: VarInt(0),
        })
        .await
    }
}
