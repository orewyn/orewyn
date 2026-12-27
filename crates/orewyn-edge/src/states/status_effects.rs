//! The packets of status effects: the own player's effects, the attributes and the
//! absorption they change, and the particles that all see
//! ([ADR-0269](../../../../docs/adr/ADR-0269-status-effects-are-synced-by-difference.md)).

use crate::model::{
    AttributeState, Effect, EffectCommand, EffectInstance, Metadata, MetadataValue, Operation,
};
use crate::protocol::generated::play::clientbound::{
    RemoveMobEffect, UpdateAttributes, UpdateMobEffect,
};
use crate::protocol::generated::types::{
    AttributeModifier, AttributeOperation, AttributeSnapshot, Particle,
};
use crate::protocol::{Identifier, PrefixedVec, VarInt, marker};

use super::control::Control;
use super::entity::data;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// Where a player's entity data keeps its yellow hearts.
const ABSORPTION: u8 = 17;
/// The bits of the flags of `update_mob_effect`.
const AMBIENT: i8 = 1;
const VISIBLE: i8 = 2;
const ICON: i8 = 4;
const BLEND: i8 = 8;
/// The opacity of the particles of an ambient effect.
const FAINT: u32 = 38;

/// The protocol ID of an effect: its place in vanilla's registry.
fn id(effect: Effect) -> VarInt {
    VarInt(effect as i32)
}

/// The particle of each effect in `shown`; those in `faint` are fainter.
pub(super) fn particles<const N: usize>(shown: u64, faint: u64) -> PrefixedVec<Particle, N> {
    let list = Effect::ALL
        .iter()
        .filter(|e| shown & e.bit() != 0)
        .map(|&e| particle(e, if faint & e.bit() == 0 { 255 } else { FAINT }))
        .collect();
    // There are fewer effects than the list holds.
    PrefixedVec::new(list).unwrap_or_default()
}

fn particle(effect: Effect, alpha: u32) -> Particle {
    match effect {
        Effect::TrialOmen => Particle::TrialOmen,
        Effect::RaidOmen => Particle::RaidOmen,
        Effect::WindCharged => Particle::SmallGust,
        Effect::Weaving => Particle::ItemCobweb,
        Effect::Oozing => Particle::ItemSlime,
        Effect::Infested => Particle::Infested,
        Effect::Freezing => Particle::Freezing,
        _ => Particle::EntityEffect {
            color: (alpha << 24 | effect.color()).cast_signed(),
        },
    }
}

fn shown(entity: i32, e: &EffectInstance) -> UpdateMobEffect {
    let flag = |on: bool, bit: i8| if on { bit } else { 0 };
    UpdateMobEffect {
        entity: VarInt(entity),
        effect: id(e.effect),
        amplifier: VarInt(i32::from(e.amplifier)),
        duration: VarInt(e.duration),
        flags: flag(e.ambient, AMBIENT)
            | flag(e.particles, VISIBLE)
            | flag(e.icon, ICON)
            | flag(e.effect == Effect::Darkness, BLEND),
    }
}

fn snapshot(ctx: &EdgeContext, state: &AttributeState) -> Result<AttributeSnapshot, EdgeError> {
    let missing = || EdgeError::Setup(format!("no attribute {}", state.attribute));
    let attribute = ctx.components.id("attribute", &state.attribute);
    let modifiers = state
        .modifiers
        .iter()
        .map(|m| {
            Ok(AttributeModifier {
                id: Identifier::minecraft(&m.id).map_err(|e| EdgeError::Setup(e.to_string()))?,
                amount: m.amount,
                operation: match m.operation {
                    Operation::AddValue => AttributeOperation::AddValue,
                    Operation::AddMultipliedBase => AttributeOperation::AddMultipliedBase,
                    Operation::AddMultipliedTotal => AttributeOperation::AddMultipliedTotal,
                },
            })
        })
        .collect::<Result<_, EdgeError>>()?;
    Ok(AttributeSnapshot {
        attribute: VarInt(attribute.ok_or_else(missing)?),
        base: state.base,
        modifiers: PrefixedVec::new(modifiers).map_err(|_| missing())?,
    })
}

/// Tells the client attributes of an entity that is not its own player.
pub(super) async fn send_attributes(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    entity: i32,
    states: &[AttributeState],
) -> Result<(), EdgeError> {
    let attributes = states.iter().map(|s| snapshot(ctx, s));
    let attributes = attributes.collect::<Result<_, _>>()?;
    let update = UpdateAttributes {
        entity: VarInt(entity),
        attributes: PrefixedVec::new(attributes)
            .map_err(|_| EdgeError::Setup("attributes".into()))?,
    };
    io.send(&update).await
}

/// Tells the client how big a living entity that is not its own player is.
pub(super) async fn send_scale(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    entity: i32,
    scale: f32,
) -> Result<(), EdgeError> {
    let state = AttributeState {
        attribute: "scale".to_owned(),
        base: scale.into(),
        modifiers: Vec::new(),
    };
    send_attributes(io, ctx, entity, &[state]).await
}

impl Control {
    /// What changed about the status effects of the client's own player.
    pub(super) async fn effects(
        &self,
        io: &mut Io<marker::Play>,
        ctx: &EdgeContext,
        command: EffectCommand,
    ) -> Result<(), EdgeError> {
        let entity = self.entity_id;
        match command {
            EffectCommand::Show(e) => io.send(&shown(entity, &e)).await,
            EffectCommand::Hide(effect) => {
                let gone = RemoveMobEffect {
                    entity_id: VarInt(entity),
                    effect: id(effect),
                };
                io.send(&gone).await
            }
            EffectCommand::Attributes(states) => {
                let attributes = states.iter().map(|s| snapshot(ctx, s));
                let attributes = attributes.collect::<Result<_, _>>()?;
                let attributes = PrefixedVec::new(attributes)
                    .map_err(|_| EdgeError::Setup("attributes".into()))?;
                let update = UpdateAttributes {
                    entity: VarInt(entity),
                    attributes,
                };
                io.send(&update).await
            }
            EffectCommand::Absorption(hearts) => {
                let entry: Metadata = (ABSORPTION, MetadataValue::Float(hearts));
                io.send(&data(ctx, entity, &[entry])?).await
            }
        }
    }
}
