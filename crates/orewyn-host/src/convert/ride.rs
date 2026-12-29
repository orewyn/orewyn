//! What a player rides, from the kernel's types to the bindings.

use crate::model::{DismountReason, Ride, VehicleMove};

use crate::plugin::host::bindings::orewyn::player::events as pe;

fn position([x, y, z]: [f64; 3]) -> pe::Position {
    pe::Position { x, y, z }
}

pub(super) fn ride(ride: &Ride) -> pe::Ride {
    pe::Ride {
        kind: ride.kind.clone(),
        uuid: ride.uuid.to_string(),
        position: position(ride.position),
        steering: ride.steering,
    }
}

pub(super) fn dismount(from: &Ride, why: DismountReason) -> pe::Dismount {
    pe::Dismount {
        vehicle: ride(from),
        reason: match why {
            DismountReason::Sneak => pe::DismountReason::Sneak,
            DismountReason::Submerged => pe::DismountReason::Submerged,
            DismountReason::Thrown => pe::DismountReason::Thrown,
            DismountReason::Teleport => pe::DismountReason::Teleport,
            DismountReason::VehicleGone => pe::DismountReason::VehicleGone,
            DismountReason::Death => pe::DismountReason::Death,
            DismountReason::Spectator => pe::DismountReason::Spectator,
            DismountReason::WorldChange => pe::DismountReason::WorldChange,
        },
    }
}

pub(super) fn vehicle_move(sent: &VehicleMove) -> pe::ClientAction {
    pe::ClientAction::VehicleMove(pe::VehicleMove {
        vehicle: ride(&sent.ride),
        to: position(sent.to.position),
        rotation: pe::Rotation {
            yaw: sent.to.yaw,
            pitch: sent.to.pitch,
        },
        on_ground: sent.to.on_ground,
    })
}
