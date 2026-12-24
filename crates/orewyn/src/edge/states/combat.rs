//! The packets of combat: health, knockback, and what a hurt looks like
//! ([ADR i0196](../../../../docs/adr/i0196-melee-damage-is-a-kernel-pipeline-with-stage-events.md)).

use crate::model::{ClientAction, CombatCommand, Hurt, MetadataValue};
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::clientbound::{
    Animate, DamageEvent, HurtAnimation, SetEntityMotion, SetHealth,
};
use crate::protocol::{LpVec3, VarInt, marker};

use super::control::Control;
use super::entity::data;
use super::others::Others;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// ponytail: food does not drain yet; #198 sends the real values.
const FULL_FOOD: (i32, f32) = (20, 5.0);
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
        let mut shown = self.others.shown.iter();
        let found = shown.find(|(_, (id, _))| *id == a.entity.0);
        found.map(|(&target, _)| ClientAction::Attack { target })
    }

    /// The commands about the client's own body in a fight.
    pub(super) async fn combat(
        &self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        command: CombatCommand,
    ) -> Result<(), EdgeError> {
        let id = VarInt(self.entity_id);
        match command {
            CombatCommand::Health(health) => {
                let (food, saturation) = (VarInt(FULL_FOOD.0), FULL_FOOD.1);
                io.send(&SetHealth {
                    health,
                    food,
                    saturation,
                })
                .await
            }
            CombatCommand::Air(air) => entry(io, ctx, self.entity_id, AIR, air).await,
            CombatCommand::Frozen(frozen) => entry(io, ctx, self.entity_id, FROZEN, frozen).await,
            CombatCommand::Velocity([x, y, z]) => {
                let movement = LpVec3::from_xyz(x, y, z);
                io.send(&SetEntityMotion { id, movement }).await
            }
            CombatCommand::Hurt { hurt, yaw } => {
                let cause = hurt.attacker.and_then(|a| self.others.shown_id(a));
                damaged(io, ctx, self.entity_id, &hurt, cause).await?;
                io.send(&HurtAnimation { id, yaw }).await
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
