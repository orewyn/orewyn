//! What a hit or a use names.

use crate::kernel::events::wire::HitTarget;
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::convert::events::handle_to_wit;

pub(super) fn target_to_wit(target: &HitTarget) -> pe::HitTarget {
    match target {
        HitTarget::Player(handle) => pe::HitTarget::Player(handle_to_wit(*handle)),
        HitTarget::Entity(e) => {
            let [x, y, z] = e.position;
            pe::HitTarget::Entity(pe::TargetEntity {
                kind: e.kind.clone(),
                plugin: e.plugin.clone(),
                number: e.number,
                position: pe::Position { x, y, z },
            })
        }
    }
}
