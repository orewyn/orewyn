//! What a hit or a use names.

use uuid::Uuid;

use crate::kernel::events::wire::HitTarget;
use crate::plugin::host::bindings::orewyn::player::events as pe;
use crate::plugin::host::convert::events::handle_to_wit;

pub(super) fn target_to_wit(target: &HitTarget) -> pe::HitTarget {
    match target {
        HitTarget::Player(handle) => pe::HitTarget::Player(handle_to_wit(*handle)),
        HitTarget::Entity(e) => {
            let [x, y, z] = e.position;
            let (uuid_high, uuid_low) = Uuid::from_u128(e.uuid).as_u64_pair();
            pe::HitTarget::Entity(pe::TargetEntity {
                kind: e.kind.clone(),
                plugin: e.plugin.clone(),
                number: e.number,
                uuid_high,
                uuid_low,
                position: pe::Position { x, y, z },
            })
        }
    }
}
