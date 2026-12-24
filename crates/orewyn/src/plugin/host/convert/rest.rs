//! The events of sleeping and respawn points, from the kernel's types to the bindings.

use crate::kernel::events::wire::{RestAct, RestCall, WakeReason};

use super::client::block;
use super::events::handle_to_wit;
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::bindings::orewyn::plugin::types as wit;

pub(super) fn rest_to_wit(call: &RestCall) -> wit::Body {
    let player = handle_to_wit(call.player);
    let at = block(call.block);
    match call.act {
        RestAct::Sleep => wit::Body::Sleep(pe::SleepRequest { player, bed: at }),
        RestAct::Wake(reason) => wit::Body::Wake(pe::WakeRequest {
            player,
            bed: at,
            reason: match reason {
                WakeReason::Asked => pe::WakeReason::Asked,
                WakeReason::Day => pe::WakeReason::Day,
                WakeReason::Hurt => pe::WakeReason::Hurt,
                WakeReason::Moved => pe::WakeReason::Moved,
                WakeReason::BedGone => pe::WakeReason::BedGone,
            },
        }),
        RestAct::RespawnPoint => {
            wit::Body::RespawnPoint(pe::RespawnPointRequest { player, block: at })
        }
    }
}
