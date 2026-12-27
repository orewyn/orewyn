//! A change of the locator bar, as its packet.

use crate::model::{WaypointChange, WaypointOp, WaypointTarget};
use crate::protocol::generated::play::clientbound::Waypoint;
use crate::protocol::generated::types::{
    TrackedWaypoint, Vec3i, WaypointIcon, WaypointOperation, WaypointTarget as Target,
};
use crate::protocol::{Either, Identifier, VarInt, marker};

use crate::edge::error::EdgeError;
use crate::edge::io::Io;

pub(super) async fn send(
    io: &mut Io<marker::Play>,
    change: WaypointChange,
) -> Result<(), EdgeError> {
    let operation = match change.op {
        WaypointOp::Track => WaypointOperation::Track,
        WaypointOp::Untrack => WaypointOperation::Untrack,
        WaypointOp::Update => WaypointOperation::Update,
    };
    let target = match change.target {
        WaypointTarget::Empty => Target::Empty,
        WaypointTarget::Block([x, y, z]) => Target::Vec3i {
            position: Vec3i {
                x: VarInt(x),
                y: VarInt(y),
                z: VarInt(z),
            },
        },
        WaypointTarget::Chunk([x, z]) => Target::Chunk {
            x: VarInt(x),
            z: VarInt(z),
        },
        WaypointTarget::Azimuth(angle) => Target::Azimuth { angle },
    };
    let color = change.icon.color.map(|c| {
        let [_, red, green, blue] = c.to_be_bytes();
        [red, green, blue]
    });
    let icon = WaypointIcon {
        style: Identifier::new(&change.icon.style)
            .map_err(|_| EdgeError::Setup("waypoint style".into()))?,
        color,
    };
    io.send(&Waypoint {
        operation,
        waypoint: TrackedWaypoint {
            id: Either::Left(change.uuid),
            icon,
            target,
        },
    })
    .await
}
