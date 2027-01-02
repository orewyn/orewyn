//! The end of a spectator's view, from the kernel's types to the bindings.

use uuid::Uuid;

use crate::model::SpectateEndReason;

use crate::plugin::host::bindings::orewyn::player::events as pe;

pub(super) fn end(target: Uuid, why: SpectateEndReason) -> pe::SpectateEnd {
    pe::SpectateEnd {
        target: target.to_string(),
        reason: match why {
            SpectateEndReason::Sneak => pe::SpectateEndReason::Sneak,
            SpectateEndReason::Teleport => pe::SpectateEndReason::Teleport,
            SpectateEndReason::GameMode => pe::SpectateEndReason::GameMode,
            SpectateEndReason::TargetLeft => pe::SpectateEndReason::TargetLeft,
            SpectateEndReason::Stopped => pe::SpectateEndReason::Stopped,
            SpectateEndReason::Switched => pe::SpectateEndReason::Switched,
        },
    }
}
