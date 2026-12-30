//! The events of the blocks that players break and place, from the kernel's types to the
//! bindings.

use crate::kernel::events::wire::{BuildAct, BuildCall};

use super::client::{block as position, face as side};
use super::events::{drops_to_wit, handle_to_wit};
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::bindings::orewyn::plugin::types as wit;

pub(super) fn build_to_wit(call: &BuildCall) -> wit::Body {
    let player = handle_to_wit(call.player);
    let updates = call
        .updates
        .iter()
        .map(|&(at, from, to)| pe::BlockUpdate {
            block: position(at),
            from,
            to,
        })
        .collect();
    match &call.act {
        BuildAct::Break {
            block,
            tool,
            drops,
            experience,
        } => wit::Body::BreakBlock(pe::BreakRequest {
            player,
            block: position(*block),
            updates,
            tool: tool.clone(),
            drops: drops_to_wit(drops.clone()),
            experience: *experience,
        }),
        BuildAct::Bucket { item } => wit::Body::UseBucket(use_to_wit(player, updates, item)),
        BuildAct::Ignite { item } => wit::Body::Ignite(use_to_wit(player, updates, item)),
        BuildAct::ItemOnBlock {
            block,
            face,
            cursor,
            item,
            block_id,
        } => {
            let [x, y, z] = cursor.map(|bits| f64::from(f32::from_bits(bits)));
            wit::Body::UseItemOnBlock(pe::ItemOnBlockRequest {
                player,
                block: position(*block),
                face: side(*face),
                cursor: pe::Position { x, y, z },
                item: item.clone(),
                block_id: block_id.clone(),
            })
        }
        BuildAct::Place { against, item } => wit::Body::PlaceBlock(pe::PlaceRequest {
            player,
            against: position(*against),
            updates,
            item: item.clone(),
        }),
    }
}

fn use_to_wit(
    player: wit::PlayerHandle,
    updates: Vec<pe::BlockUpdate>,
    item: &str,
) -> pe::UseRequest {
    // The kernel raises no use that changes nothing.
    let block = updates
        .first()
        .map_or_else(|| position([0; 3]), |u| u.block);
    pe::UseRequest {
        player,
        block,
        updates,
        item: item.to_owned(),
    }
}
