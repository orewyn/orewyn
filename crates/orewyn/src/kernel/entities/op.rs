//! What the outside asks of an entity.

use orewyn_shared::world::physics::Drive;
use uuid::Uuid;

use crate::kernel::Act;
use crate::kernel::placed::PlacedEdit;
use crate::model::Metadata;

/// One change of an entity, applied at the end of a tick. The caller names entities by UUID.
#[derive(Debug, Clone, PartialEq)]
pub enum EntityOp {
    /// A new entity. Nothing happens when the UUID is taken or the type is unknown.
    Spawn {
        /// The world ID.
        world: String,
        /// Its UUID.
        uuid: Uuid,
        /// Its type, without `minecraft:`.
        kind: String,
        /// The extra number of its spawn packet, such as a block state.
        data: i32,
        /// Where it is.
        position: [f64; 3],
    },
    /// Put an entity somewhere: a move or a teleport, which tracking tells apart by distance.
    Move {
        /// Which.
        uuid: Uuid,
        /// Where it is.
        position: [f64; 3],
        /// `[yaw, pitch]`.
        rotation: [f32; 2],
        /// Whether it stands on the ground.
        on_ground: bool,
    },
    /// Give an entity a velocity, in blocks per tick.
    Push {
        /// Which.
        uuid: Uuid,
        /// The velocity.
        velocity: [f64; 3],
    },
    /// Steer a mob that walks, until this changes: what a goal or a path asks of it.
    Drive {
        /// Which.
        uuid: Uuid,
        /// Where it faces, in degrees.
        yaw: f32,
        /// The inputs, speed and jump.
        drive: Drive,
    },
    /// Set values of its synchronised data.
    Describe {
        /// Which.
        uuid: Uuid,
        /// The values.
        metadata: Vec<Metadata>,
    },
    /// Let an entity ride another, or get off with `None`.
    Ride {
        /// The rider.
        rider: Uuid,
        /// What it rides.
        vehicle: Option<Uuid>,
    },
    /// Change a placed armour stand or item frame. Nothing happens when it is gone or of
    /// another kind.
    Placed {
        /// The world ID.
        world: String,
        /// Which.
        uuid: Uuid,
        /// What happens to it.
        change: PlacedEdit,
    },
    /// Act on a player or an entity, whoever spawned it.
    Act {
        /// Which.
        uuid: Uuid,
        /// What happens to it.
        act: Box<Act>,
    },
    /// Take an entity away. Its riders get off.
    Remove {
        /// Which.
        uuid: Uuid,
    },
}
