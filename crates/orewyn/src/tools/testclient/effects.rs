//! What a client sees of status effects.

use std::time::Duration;

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::KeepAlive;
use crate::protocol::generated::types::{EntityDataValue, Particle};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

/// Where a player's entity data keeps the particles and the yellow hearts.
const PARTICLES: u8 = 10;
const ABSORPTION: u8 = 17;

/// Something that a status effect showed.
#[derive(Debug, Clone, PartialEq)]
pub enum Effected {
    /// An effect of the client's own player started or changed.
    Started {
        /// The ID in the mob effect registry.
        effect: i32,
        /// The level minus one.
        amplifier: i32,
        /// Ticks, or -1 for ever.
        duration: i32,
        /// 1 ambient, 2 visible, 4 icon, 8 blend.
        flags: i8,
    },
    /// An effect ended.
    Ended(i32),
    /// An attribute of the client's own player: what its modifiers add or multiply by.
    Attribute {
        /// The ID in the attribute registry.
        attribute: i32,
        /// The amounts of its modifiers.
        amounts: Vec<f64>,
    },
    /// The effect particles of an entity, by their colours.
    Particles {
        /// The entity.
        id: i32,
        /// ARGB.
        colors: Vec<i32>,
    },
    /// The yellow hearts of an entity.
    Absorption(f32),
    /// The client's own health.
    Health(f32),
}

fn effected(packet: &Clientbound, out: &mut Vec<Effected>) {
    match packet {
        Clientbound::UpdateMobEffect(e) => out.push(Effected::Started {
            effect: e.effect.0,
            amplifier: e.amplifier.0,
            duration: e.duration.0,
            flags: e.flags,
        }),
        Clientbound::RemoveMobEffect(e) => out.push(Effected::Ended(e.effect.0)),
        Clientbound::UpdateAttributes(u) => {
            out.extend(u.attributes.iter().map(|a| Effected::Attribute {
                attribute: a.attribute.0,
                amounts: a.modifiers.iter().map(|m| m.amount).collect(),
            }));
        }
        Clientbound::SetHealth(h) => out.push(Effected::Health(h.health)),
        Clientbound::SetEntityData(d) => {
            for (index, value) in d.values.items() {
                match (*index, value) {
                    (PARTICLES, EntityDataValue::Particles { value }) => {
                        let color = |p: &Particle| match p {
                            Particle::EntityEffect { color } => Some(*color),
                            _ => None,
                        };
                        out.push(Effected::Particles {
                            id: d.id.0,
                            colors: value.iter().filter_map(color).collect(),
                        });
                    }
                    (ABSORPTION, EntityDataValue::Float { value }) => {
                        out.push(Effected::Absorption(*value));
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
}

impl TestClient {
    /// What status effects show within `time`. Keep-alives are answered; other packets are
    /// dropped.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn effected_for(&mut self, time: Duration) -> Result<Vec<Effected>, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        let mut out = Vec::new();
        loop {
            let packet = match tokio::time::timeout_at(deadline, self.recv_play()).await {
                Err(_) => return Ok(out),
                Ok(p) => p?,
            };
            if let Clientbound::KeepAlive(k) = packet {
                self.send_packet(&KeepAlive { id: k.id }).await?;
            } else {
                effected(&packet, &mut out);
            }
        }
    }
}
