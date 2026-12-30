//! The events of a player's items, from the kernel's types to the bindings.

use crate::kernel::events::wire::{ItemActKind, ItemCall};

use super::events::handle_to_wit;
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::bindings::orewyn::plugin::types as wit;

pub(super) fn item_to_wit(call: &ItemCall) -> wit::Body {
    let player = handle_to_wit(call.player);
    let item = call.item.clone();
    let count = call.count;
    let request = |player, item| pe::ItemRequest {
        player,
        item,
        count,
    };
    match call.act {
        ItemActKind::Drop => wit::Body::DropItem(request(player, item)),
        ItemActKind::Pickup => wit::Body::PickupItem(request(player, item)),
        ItemActKind::Consume => wit::Body::ConsumeItem(pe::ConsumeRequest {
            player,
            item,
            count: call.count,
            stack: call.stack.clone(),
        }),
        ItemActKind::Damage { damage, breaks } => wit::Body::DamageItem(pe::ItemDamageRequest {
            player,
            item,
            damage,
            breaks,
        }),
    }
}
