//! The options of a particle that name an item or a place.

use crate::model::item::ItemStack;
use crate::model::particles::VibrationTarget;
use crate::protocol::generated::types::{ItemStack as Wire, ItemStackTemplate, PositionSource};
use crate::protocol::{Position, VarInt};

use crate::edge::components::ComponentCodec;
use crate::edge::states::entity::object_id;
use crate::edge::states::items;

/// The item of an item particle.
pub(super) fn template(codec: &ComponentCodec, stack: &ItemStack) -> Option<ItemStackTemplate> {
    match items::wire(codec, Some(stack)) {
        Wire::Stack {
            count,
            item,
            components,
        } => Some(ItemStackTemplate {
            item,
            count,
            components,
        }),
        Wire::Empty => None,
    }
}

/// `None` for a block that no packet can name.
pub(super) fn destination(to: VibrationTarget) -> Option<PositionSource> {
    Some(match to {
        VibrationTarget::Block([x, y, z]) => PositionSource::Block {
            pos: Position::new(x, y, z).ok()?,
        },
        // The kernel resolves a UUID before it sends.
        VibrationTarget::Uuid { .. } => return None,
        VibrationTarget::Entity { id, y_offset } => PositionSource::Entity {
            entity_id: VarInt(object_id(id)),
            y_offset,
        },
    })
}
