//! The events of death and respawn, from the kernel's types to the bindings.

use crate::kernel::events::wire::LifeCall;

use super::events::handle_to_wit;
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::bindings::orewyn::plugin::types as wit;

pub(super) fn life_to_wit(call: &LifeCall) -> wit::Body {
    match call {
        LifeCall::Death {
            player,
            killer,
            kind,
            ..
        } => wit::Body::Death(pe::DeathRequest {
            player: handle_to_wit(*player),
            killer: killer.map(handle_to_wit),
            kind: kind.clone(),
        }),
        LifeCall::Respawn { player, to } => wit::Body::Respawn(pe::RespawnRequest {
            player: handle_to_wit(*player),
            to: to.clone(),
        }),
    }
}
