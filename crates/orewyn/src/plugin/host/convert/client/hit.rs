//! Hits and lightning strikes on their way to a plugin.

use super::super::entity_to_wit;
use super::super::events::handle_to_wit;
use super::{block, target};
use crate::kernel::events::wire::{DamageCall, LightningCall, LightningCause};
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::bindings::orewyn::plugin::types as wit;

pub(in crate::plugin::host::convert) fn lightning_to_wit(
    call: &LightningCall,
) -> pe::LightningStrike {
    pe::LightningStrike {
        position: block(call.position),
        cause: match call.cause {
            LightningCause::Weather => pe::LightningCause::Weather,
            LightningCause::Channeling => pe::LightningCause::Channeling,
            LightningCause::Command => pe::LightningCause::Command,
            LightningCause::Trap => pe::LightningCause::Trap,
        },
    }
}

/// A hit on a player, or on a mob.
pub(in crate::plugin::host::convert) fn hit_to_wit(call: DamageCall) -> wit::Body {
    let hit = damage_to_wit(&call);
    match call.mob {
        Some(mob) => wit::Body::EntityDamage(wit::EntityDamageRequest {
            entity: entity_to_wit(mob),
            hit,
        }),
        None => wit::Body::Damage(hit),
    }
}

fn damage_to_wit(call: &DamageCall) -> pe::DamageRequest {
    pe::DamageRequest {
        player: handle_to_wit(call.player),
        attacker: call.attacker.map(handle_to_wit),
        attacker_mob: call.attacker_mob.as_ref().map(target::entity_to_wit),
        kind: call.kind.clone(),
        damage: call.damage,
        armor: call.armor,
        toughness: call.toughness,
        armor_effectiveness: call.armor_effectiveness,
        resistance: call.resistance,
        protection: call.protection,
        absorption: call.absorption,
    }
}
