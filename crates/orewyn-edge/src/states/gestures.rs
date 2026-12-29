//! The packets of what another player holds, wears, swings and mines
//! ([ADR-0256](../../../../docs/adr/ADR-0256-equipment-swings-and-cracks.md)).

use crate::edge::states::position::position;
use crate::model::{EquipmentSlot, Equipped, Hand, SwingKind, pack_degrees};
use crate::protocol::generated::play::clientbound::TakeItemEntity;
use crate::protocol::generated::play::clientbound::{
    BlockDestruction, EntityEvent, MoveEntityRot, RotateHead, SetEquipment, SwingAnimation,
};
use crate::protocol::generated::types::{InteractionHand, SwingAnimationType, SwingStyle};
use crate::protocol::{Angle, Chained, VarInt, marker};

use super::items::wire;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// The entity event of the death animation.
const DEATH_ANIMATION: i8 = 3;


/// The progress that takes cracks away: any value over 9.
const NO_CRACKS: u8 = u8::MAX;

/// The protocol's number of a slot, vanilla's `EquipmentSlot` order.
const fn number(slot: EquipmentSlot) -> u8 {
    match slot {
        EquipmentSlot::MainHand => 0,
        EquipmentSlot::OffHand => 1,
        EquipmentSlot::Feet => 2,
        EquipmentSlot::Legs => 3,
        EquipmentSlot::Chest => 4,
        EquipmentSlot::Head => 5,
        EquipmentSlot::Body => 6,
        EquipmentSlot::Saddle => 7,
    }
}

pub(super) async fn equip(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    entity: i32,
    slots: &[Equipped],
) -> Result<(), EdgeError> {
    let slots = slots
        .iter()
        .map(|(slot, stack)| (number(*slot), wire(&ctx.components, stack.as_ref())))
        .collect();
    let slots = Chained::new(slots).ok_or_else(|| EdgeError::Setup("equipment".into()))?;
    io.send(&SetEquipment {
        entity: VarInt(entity),
        slots,
    })
    .await
}

/// Turns an entity's head and body.
pub(super) async fn turn(
    io: &mut Io<marker::Play>,
    entity: i32,
    yaw: f32,
    pitch: f32,
) -> Result<(), EdgeError> {
    let entity_id = VarInt(entity);
    let y_rot = Angle(pack_degrees(yaw));
    io.send(&MoveEntityRot {
        entity_id,
        on_ground: true,
        y_rot,
        x_rot: Angle(pack_degrees(pitch)),
    })
    .await?;
    io.send(&RotateHead {
        entity_id,
        y_head_rot: y_rot,
    })
    .await
}

pub(super) async fn swing(
    io: &mut Io<marker::Play>,
    entity: i32,
    hand: Hand,
    animation: crate::model::SwingAnimation,
) -> Result<(), EdgeError> {
    let hand = match hand {
        Hand::Main => InteractionHand::MainHand,
        Hand::Off => InteractionHand::OffHand,
    };
    io.send(&SwingAnimation {
        entity: VarInt(entity),
        hand,
        animation: SwingStyle {
            kind: match animation.kind {
                SwingKind::None => SwingAnimationType::None,
                SwingKind::Whack => SwingAnimationType::Whack,
                SwingKind::Stab => SwingAnimationType::Stab,
            },
            duration: VarInt(i32::try_from(animation.ticks).unwrap_or(i32::MAX)),
        },
    })
    .await
}

pub(super) async fn status(
    io: &mut Io<marker::Play>,
    entity_id: i32,
    event_id: i8,
) -> Result<(), EdgeError> {
    io.send(&EntityEvent {
        entity_id,
        event_id,
    })
    .await
}

pub(super) async fn cracks(
    io: &mut Io<marker::Play>,
    entity: i32,
    at: [i32; 3],
    stage: Option<u8>,
) -> Result<(), EdgeError> {
    let pos = position(at)?;
    io.send(&BlockDestruction {
        id: VarInt(entity),
        pos,
        progress: stage.unwrap_or(NO_CRACKS),
    })
    .await
}

/// An entity falls over.
pub(super) async fn died(io: &mut Io<marker::Play>, entity: i32) -> Result<(), EdgeError> {
    status(io, entity, DEATH_ANIMATION).await
}

/// An item or an orb flies to the player who takes it.
pub(super) async fn collect(
    io: &mut Io<marker::Play>,
    item: i32,
    collector: i32,
    amount: u32,
) -> Result<(), EdgeError> {
    io.send(&TakeItemEntity {
        item: VarInt(item),
        collector: VarInt(collector),
        amount: VarInt(i32::try_from(amount).unwrap_or(i32::MAX)),
    })
    .await
}
