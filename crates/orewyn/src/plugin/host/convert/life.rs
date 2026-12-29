//! The events of death and respawn, from the kernel's types to the bindings.

use crate::kernel::events::wire::{LifeCall, MobDeathCall};

use super::entity_to_wit;
use super::events::{drops_to_wit, handle_to_wit};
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

pub(super) fn mob_death_to_wit(call: MobDeathCall) -> wit::Body {
    wit::Body::EntityDeath(wit::EntityDeathRequest {
        entity: entity_to_wit(call.entity),
        killer: call.killer.map(handle_to_wit),
        killer_mob: call.killer_mob.map(entity_to_wit),
        killer_charged: call.killer_charged,
        kind: call.kind,
        drops: drops_to_wit(call.drops),
        experience: call.experience,
    })
}
