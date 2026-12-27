//! What a player does with a vehicle: getting on and off it, and steering it
//! ([ADR-0569](../../../../docs/adr/ADR-0569-plugins-see-rides.md)).

use super::decisions::{Cancellable, FieldDef};
use super::player::MOVE_FIELDS;
use super::{Event, Raised};
use crate::clients::Ride;
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;
use crate::{Rotation, Vec3};

/// Why a player got off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DismountReason {
    /// The player sneaked.
    Sneak,
    /// The vehicle was under water for too long.
    Submerged,
    /// The vehicle threw it off, as a bubble column does.
    Thrown,
    /// The player was teleported.
    Teleport,
    /// The vehicle is gone, such as a broken boat.
    VehicleGone,
    /// The player died.
    Death,
    /// The player became a spectator.
    Spectator,
    /// The player went to another world.
    WorldChange,
}

/// `orewyn:player/mount`: a player got on a vehicle.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerMount {
    /// The player.
    pub player: PlayerHandle,
    /// The vehicle.
    pub vehicle: Ride,
}

/// `orewyn:player/dismount`: a player got off a vehicle. A player that leaves the instance
/// raises only `orewyn:player/leave`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerDismount {
    /// The player.
    pub player: PlayerHandle,
    /// The vehicle, as it was when the player got off.
    pub vehicle: Ride,
    /// Why.
    pub reason: DismountReason,
}

/// `orewyn:player/vehicle-move`: one move of a vehicle that the client of its driver sends.
/// A cancel puts the client's vehicle back where the instance has it, and nobody else sees
/// the refused place.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerVehicleMove {
    /// The player.
    pub player: PlayerHandle,
    /// Orders this against other client events.
    pub seq: u64,
    /// The vehicle, where the instance had it when the move arrived. Several moves that one
    /// tick takes see the same place.
    pub vehicle: Ride,
    /// `[x, y, z]`, where the client says the vehicle is now.
    pub to: Vec3,
    /// `[yaw, pitch]` of the vehicle.
    pub rotation: Rotation,
    /// The client says that the vehicle stands on a block.
    pub on_ground: bool,
}

macro_rules! ride_events {
    ($($event:ident => $name:literal),* $(,)?) => {$(
        impl Event for $event {
            const NAME: &'static str = $name;

            fn from_raised(raised: &Raised) -> Option<&Self> {
                match raised {
                    Raised::$event(e) => Some(e),
                    _ => None,
                }
            }
        }
    )*};
}

ride_events!(
    PlayerMount => "orewyn:player/mount",
    PlayerDismount => "orewyn:player/dismount",
    PlayerVehicleMove => "orewyn:player/vehicle-move",
);

// It has the one `cancel` field of a move.
impl Cancellable for PlayerVehicleMove {
    const FIELDS: &'static [FieldDef] = MOVE_FIELDS;
}

fn ride(r: pe::Ride) -> Ride {
    Ride {
        kind: r.kind,
        uuid: r.uuid,
        position: [r.position.x, r.position.y, r.position.z].into(),
        steering: r.steering,
    }
}

pub(super) fn mount(player: PlayerHandle, on: pe::Ride) -> Raised {
    Raised::PlayerMount(PlayerMount {
        player,
        vehicle: ride(on),
    })
}

pub(super) fn dismount(player: PlayerHandle, from: pe::Dismount) -> Raised {
    Raised::PlayerDismount(PlayerDismount {
        player,
        vehicle: ride(from.vehicle),
        reason: match from.reason {
            pe::DismountReason::Sneak => DismountReason::Sneak,
            pe::DismountReason::Submerged => DismountReason::Submerged,
            pe::DismountReason::Thrown => DismountReason::Thrown,
            pe::DismountReason::Teleport => DismountReason::Teleport,
            pe::DismountReason::VehicleGone => DismountReason::VehicleGone,
            pe::DismountReason::Death => DismountReason::Death,
            pe::DismountReason::Spectator => DismountReason::Spectator,
            pe::DismountReason::WorldChange => DismountReason::WorldChange,
        },
    })
}

pub(super) fn moved(player: PlayerHandle, seq: u64, m: pe::VehicleMove) -> Raised {
    Raised::PlayerVehicleMove(PlayerVehicleMove {
        player,
        seq,
        vehicle: ride(m.vehicle),
        to: [m.to.x, m.to.y, m.to.z].into(),
        rotation: [m.rotation.yaw, m.rotation.pitch].into(),
        on_ground: m.on_ground,
    })
}
