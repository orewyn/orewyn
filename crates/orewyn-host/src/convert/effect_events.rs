//! The effect change event, from the kernel's types to the bindings.

use crate::kernel::events::wire::EffectCall;
use crate::model::{EffectChange, EffectInstance};

use super::events::handle_to_wit;
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::bindings::orewyn::plugin::types as wit;

pub(super) fn effect_to_wit(call: &EffectCall) -> wit::Body {
    let (action, effect, e) = match &call.change {
        EffectChange::Give(new) => (pe::EffectAction::Add, new.effect, Some(new)),
        EffectChange::Take(effect) => (pe::EffectAction::Remove, *effect, call.had.as_ref()),
    };
    wit::Body::EffectChange(pe::EffectRequest {
        player: handle_to_wit(call.player),
        effect: effect.name().to_owned(),
        action,
        amplifier: e.map_or(0, |e| e.amplifier),
        duration: e.map_or(0, |e| e.duration),
        particles: e.is_some_and(|e: &EffectInstance| e.particles),
    })
}
