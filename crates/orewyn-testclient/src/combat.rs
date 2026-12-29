//! What a client sees and does in a fight.

use std::time::Duration;

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::play::serverbound::{Attack, ClientCommand, Interact};
use crate::protocol::generated::types::{
    ClientCommandAction, Difficulty, EntityDataValue, InteractionHand,
};
use crate::protocol::{LpVec3, Nbt, TextComponent, VarInt};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

/// Something that a fight showed.
#[derive(Debug, Clone, PartialEq)]
pub enum Fought {
    /// The client's own health.
    Health(f32),
    /// The client's own food points and saturation, after its health.
    Food {
        /// Food points, 0 to 20.
        food: i32,
        /// Saturation.
        saturation: f32,
    },
    /// The food or drink in use is finished.
    Consumed,
    /// A totem of undying saved this entity.
    Totem(i32),
    /// The difficulty that the client was told.
    Difficulty(Difficulty),
    /// An entity took damage: its ID, the damage type ID and who caused it.
    Damaged {
        /// The entity.
        id: i32,
        /// The position in the damage type registry.
        kind: i32,
        /// The attacker's entity ID, if it named one.
        cause: Option<i32>,
    },
    /// The client's own entity flinched.
    Flinched(i32),
    /// An entity got a velocity.
    Velocity {
        /// The entity.
        id: i32,
        /// Blocks per tick.
        velocity: (f64, f64, f64),
    },
    /// An entity was pushed: added to its velocity, as by a burst.
    Impulse {
        /// The entity.
        id: i32,
        /// Blocks per tick.
        velocity: (f64, f64, f64),
    },
    /// The air of an entity, in ticks.
    Air(i32),
    /// The ticks of cold of an entity.
    Frozen(i32),
    /// Whether flames show on an entity.
    Burning(bool),
    /// An entity played an animation: 1 is a critical hit.
    Animated {
        /// The entity.
        id: i32,
        /// Which.
        action: u8,
    },
    /// An entity died and falls over.
    Fell(i32),
    /// The client died: the message of its death screen, as `key(name,name)`, or empty.
    Died(String),
    /// A system message that the client translates, as `key(name,name)`.
    Translated(String),
    /// Whether the client is to respawn without the death screen.
    ImmediateRespawn(bool),
    /// Something exploded.
    Exploded,
}

/// The entity event of the death animation, and the game event of `immediate_respawn`.
const DEATH_ANIMATION: i8 = 3;
const IMMEDIATE_RESPAWN: u8 = 11;
const USE_FINISHED: i8 = 9;
const TOTEM_ANIMATION: i8 = 35;

/// `key(argument,argument)` of a translated component.
fn translated(text: &TextComponent) -> Option<String> {
    let Nbt::Compound(c) = text.as_nbt() else {
        return None;
    };
    let key = c.get("translate").and_then(Nbt::as_str)?;
    let args: Vec<String> = match c.get("with") {
        Some(Nbt::List(list)) => list.items().iter().filter_map(argument).collect(),
        _ => Vec::new(),
    };
    Some(format!("{key}({})", args.join(",")))
}

/// One argument of a translation: its text, or the translation that it is.
fn argument(n: &Nbt) -> Option<String> {
    let Nbt::Compound(c) = n else {
        return n.as_str().map(str::to_owned);
    };
    match c.get("text").and_then(Nbt::as_str) {
        Some(text) => Some(text.to_owned()),
        None => TextComponent::from_nbt(n.clone())
            .ok()
            .and_then(|t| translated(&t)),
    }
}

fn fought(packet: &Clientbound) -> Option<Fought> {
    Some(match packet {
        Clientbound::SetHealth(h) => Fought::Health(h.health),
        Clientbound::ChangeDifficulty(d) => Fought::Difficulty(d.difficulty),
        Clientbound::DamageEvent(d) => Fought::Damaged {
            id: d.entity_id.0,
            kind: d.source_type.0,
            cause: (d.source_cause_id.0 > 0).then(|| d.source_cause_id.0 - 1),
        },
        Clientbound::HurtAnimation(h) => Fought::Flinched(h.id.0),
        Clientbound::SetEntityMotion(m) => Fought::Velocity {
            id: m.id.0,
            velocity: m.movement.to_xyz(),
        },
        Clientbound::AddEntityMotion(m) => Fought::Impulse {
            id: m.id.0,
            velocity: m.impulse.to_xyz(),
        },
        Clientbound::Animate(a) => Fought::Animated {
            id: a.id.0,
            action: a.action,
        },
        Clientbound::SetEntityData(d) => {
            let mut found = d.values.items().iter();
            return found.find_map(|(index, value)| vital(*index, value));
        }
        Clientbound::EntityEvent(e) if e.event_id == USE_FINISHED => Fought::Consumed,
        Clientbound::EntityEvent(e) if e.event_id == DEATH_ANIMATION => Fought::Fell(e.entity_id),
        Clientbound::EntityEvent(e) if e.event_id == TOTEM_ANIMATION => Fought::Totem(e.entity_id),
        Clientbound::PlayerCombatKill(k) => {
            Fought::Died(translated(&k.message).unwrap_or_default())
        }
        Clientbound::SystemChat(c) => Fought::Translated(translated(&c.content)?),
        Clientbound::GameEvent(e) if e.event == IMMEDIATE_RESPAWN => {
            Fought::ImmediateRespawn(e.param > 0.0)
        }
        Clientbound::Explode(_) => Fought::Exploded,
        _ => return None,
    })
}

/// The entity data that the surroundings change.
fn vital(index: u8, value: &EntityDataValue) -> Option<Fought> {
    match (index, value) {
        (0, EntityDataValue::Byte { value }) => Some(Fought::Burning(value & 1 == 1)),
        (1, EntityDataValue::Int { value }) => Some(Fought::Air(value.0)),
        (7, EntityDataValue::Int { value }) => Some(Fought::Frozen(value.0)),
        _ => None,
    }
}

impl TestClient {
    /// Attacks an entity, and swings the arm as a client does after it.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn attack(&mut self, entity: i32) -> Result<(), ClientError> {
        self.send_packet(&Attack {
            entity: VarInt(entity),
        })
        .await?;
        self.swing().await
    }

    /// Uses an entity with a hand, as a right click on it does.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn use_entity(
        &mut self,
        entity: i32,
        hand: InteractionHand,
    ) -> Result<(), ClientError> {
        self.use_entity_at(entity, hand, 0.0).await
    }

    /// Uses an entity with a hand, `height` above its feet.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn use_entity_at(
        &mut self,
        entity: i32,
        hand: InteractionHand,
        height: f64,
    ) -> Result<(), ClientError> {
        self.send_packet(&Interact {
            entity: VarInt(entity),
            hand,
            location: LpVec3::from_xyz(0.0, height, 0.0),
            secondary_action: false,
        })
        .await
    }

    /// Presses the button of the death screen.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn respawn(&mut self) -> Result<(), ClientError> {
        let action = ClientCommandAction::PerformRespawn;
        self.send_packet(&ClientCommand { action }).await
    }

    /// What the fight shows within `time`. Keep-alives are answered; other packets are
    /// dropped.
    ///
    /// # Errors
    ///
    /// Fails on a closed connection or a bad packet.
    pub async fn fought_for(&mut self, time: Duration) -> Result<Vec<Fought>, ClientError> {
        let deadline = tokio::time::Instant::now() + time;
        let mut out = Vec::new();
        while let Some(packet) = self.next_play_by(deadline).await? {
            if let Some(f) = fought(&packet) {
                out.push(f);
                if let Clientbound::SetHealth(h) = packet {
                    out.push(Fought::Food {
                        food: h.food.0,
                        saturation: h.saturation,
                    });
                }
            }
        }
        Ok(out)
    }
}
