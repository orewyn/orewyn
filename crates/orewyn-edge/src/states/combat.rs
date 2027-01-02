//! The packets of combat: health, knockback, what a hurt looks like and the death screen
//! ([ADR-0266](../../../../docs/adr/ADR-0266-melee-damage-is-a-kernel-pipeline-with-stage-events.md),
//! [ADR-0270](../../../../docs/adr/ADR-0270-death-and-respawn.md)).

use super::gestures;
use super::interact;
use crate::model::{ClientAction, CombatCommand, DeathMessage, Hurt, MetadataValue, Text};
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::clientbound::{
    AddEntityMotion, Animate, DamageEvent, GameEvent, HurtAnimation, PlayerCombatKill,
    SetEntityMotion, SetHealth, SystemChat,
};
use crate::protocol::{LpVec3, Nbt, NbtCompound, NbtList, TextComponent, VarInt, marker};

use super::control::Control;
use super::entity::{data, part_of};
use super::explosion::explosion;
use super::others::Others;
use super::totem;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world::{component, setup};

/// Entity event: the use of an item is over.
const USE_FINISHED: i8 = 9;
/// Game event: whether the client respawns without its death screen.
const IMMEDIATE_RESPAWN: u8 = 11;
/// Where the entity data keeps the air and the ticks of cold.
const AIR: u8 = 1;
const FROZEN: u8 = 7;
const CRITICAL: u8 = 1;
const MAGIC_CRITICAL: u8 = 2;

impl Others {
    /// The client's ID of an entity that it shows, by kernel ID.
    pub(super) fn shown_id(&self, id: u64) -> Option<i32> {
        self.shown.get(&id).map(|&(client, _)| client)
    }

    /// The hurt of an entity that the client shows. `own` is the client's own entity,
    /// which it does not show but which may be the attacker, by its kernel ID.
    pub(super) async fn hurt(
        &self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        id: u64,
        hurt: &Hurt,
        own: i32,
    ) -> Result<(), EdgeError> {
        let Some(client) = self.shown_id(id) else {
            return Ok(());
        };
        let cause = hurt.attacker.map(|a| self.shown_id(a).unwrap_or(own));
        damaged(io, ctx, client, hurt, cause).await
    }
}

impl Control {
    /// The attack that a packet reports. Only an entity that the client shows can be hit.
    pub(super) fn attack(&self, packet: &Serverbound) -> Option<ClientAction> {
        let Serverbound::Attack(a) = packet else {
            return None;
        };
        let shown = |wanted: i32| {
            let mut all = self.others.shown.iter();
            all.find(|(_, (id, _))| *id == wanted)
                .map(|(&target, _)| target)
        };
        let part = || {
            let (whole, head) = part_of(a.entity.0)?;
            Some((shown(whole)?, head))
        };
        let (target, head) = shown(a.entity.0)
            .map(|target| (target, false))
            .or_else(part)?;
        Some(ClientAction::Attack { target, head })
    }

    /// The use of an entity that a packet reports. Only one that the client shows can be used.
    pub(super) fn use_entity(&self, packet: &Serverbound) -> Option<ClientAction> {
        let Serverbound::Interact(used) = packet else {
            return None;
        };
        let mut shown = self.others.shown.iter();
        let (&target, _) = shown.find(|(_, (id, _))| *id == used.entity.0)?;
        let hand = interact::hand(used.hand);
        #[expect(clippy::cast_possible_truncation, reason = "a height of a few blocks")]
        let height = used.location.to_xyz().1 as f32;
        Some(ClientAction::UseEntity {
            target,
            hand,
            height,
        })
    }

    /// The commands about the client's own body in a fight.
    pub(super) async fn combat(
        &mut self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        command: CombatCommand,
    ) -> Result<(), EdgeError> {
        let id = VarInt(self.entity_id);
        match command {
            CombatCommand::Effects(command) => self.effects(io, ctx, command).await,
            CombatCommand::LastDeath(at) => {
                self.last_death = at;
                Ok(())
            }
            CombatCommand::Health {
                health,
                food,
                saturation,
            } => {
                let food = VarInt(i32::try_from(food).unwrap_or(0));
                io.send(&SetHealth {
                    health,
                    food,
                    saturation,
                })
                .await
            }
            CombatCommand::Status(event) => gestures::status(io, self.entity_id, event).await,
            CombatCommand::TotemOf { slot, item, held } => {
                totem::show(io, ctx, self.entity_id, slot, &item, held.as_deref()).await
            }
            CombatCommand::Tilt(yaw) => io.send(&HurtAnimation { id, yaw }).await,
            CombatCommand::Consumed => gestures::status(io, self.entity_id, USE_FINISHED).await,
            CombatCommand::Air(air) => entry(io, ctx, self.entity_id, AIR, air).await,
            CombatCommand::Frozen(frozen) => entry(io, ctx, self.entity_id, FROZEN, frozen).await,
            CombatCommand::Velocity([x, y, z]) => {
                let movement = LpVec3::from_xyz(x, y, z);
                io.send(&SetEntityMotion { id, movement }).await
            }
            CombatCommand::Explosion {
                center,
                radius,
                blocks,
                sound,
            } => {
                let blast = explosion(center, radius, blocks, sound);
                io.send(&blast).await
            }
            CombatCommand::Impulse(push) => {
                let impulse = AddEntityMotion {
                    id: VarInt(self.entity_id),
                    impulse: LpVec3::from_xyz(push[0], push[1], push[2]),
                };
                io.send(&impulse).await
            }
            CombatCommand::Hurt { hurt, yaw } => {
                let cause = hurt.attacker.and_then(|a| self.others.shown_id(a));
                damaged(io, ctx, self.entity_id, &hurt, cause).await?;
                io.send(&HurtAnimation { id, yaw }).await
            }
            CombatCommand::Died { message, immediate } => {
                let param = if immediate { 1.0 } else { 0.0 };
                let event = IMMEDIATE_RESPAWN;
                io.send(&GameEvent { event, param }).await?;
                io.send(&PlayerCombatKill {
                    player_id: id,
                    message: match message {
                        Some(message) => translated(&message)?,
                        None => component(&Text::default())?,
                    },
                })
                .await
            }
            CombatCommand::Announce(message) => {
                io.send(&SystemChat {
                    content: translated(&message)?,
                    overlay: false,
                })
                .await
            }
        }
    }
}

/// One number of the client's own entity data.
async fn entry(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    entity: i32,
    index: u8,
    value: i32,
) -> Result<(), EdgeError> {
    io.send(&data(ctx, entity, &[(index, MetadataValue::Int(value))])?)
        .await
}

/// The flash and sound of a hurt entity, and the particles of a critical hit.
async fn damaged(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    entity: i32,
    hurt: &Hurt,
    cause: Option<i32>,
) -> Result<(), EdgeError> {
    let types = &ctx.sync.damage_types;
    let Some(source_type) = types.iter().position(|t| *t == hurt.kind) else {
        return Ok(());
    };
    let cause = VarInt(cause.map_or(0, |id| id + 1));
    io.send(&DamageEvent {
        entity_id: VarInt(entity),
        source_type: VarInt(i32::try_from(source_type).unwrap_or(0)),
        source_cause_id: cause,
        source_direct_id: cause,
        source_position: None,
    })
    .await?;
    let Some(magic) = hurt.critical else {
        return Ok(());
    };
    io.send(&Animate {
        id: VarInt(entity),
        action: if magic { MAGIC_CRITICAL } else { CRITICAL },
    })
    .await
}

/// A component that the client translates, with each name as a plain argument.
fn translated(message: &DeathMessage) -> Result<TextComponent, EdgeError> {
    let name =
        |n: &String| Nbt::Compound(NbtCompound::default().with("text", Nbt::String(n.clone())));
    let link = message.link.as_ref().map(|key| {
        let inner = NbtCompound::default().with("translate", Nbt::String(key.clone()));
        let with = NbtList::new(vec![Nbt::Compound(inner)]).map_err(|e| setup(&e))?;
        Ok::<_, EdgeError>(Nbt::Compound(
            NbtCompound::default()
                .with("translate", Nbt::String("chat.square_brackets".to_owned()))
                .with("with", Nbt::List(with)),
        ))
    });
    let mut args: Vec<Nbt> = message.args.iter().map(name).collect();
    args.extend(link.transpose()?);
    let args = NbtList::new(args).map_err(|e| setup(&e))?;
    let component = NbtCompound::default()
        .with("translate", Nbt::String(message.key.clone()))
        .with("with", Nbt::List(args));
    TextComponent::from_nbt(Nbt::Compound(component)).map_err(|e| setup(&e))
}
