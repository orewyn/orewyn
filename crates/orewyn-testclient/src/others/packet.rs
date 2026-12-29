//! What a packet shows about others.

use super::Other;
use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::types::{EntityDataValue, PositionPath};
use crate::tools::testclient::gestures::gesture;

pub(super) fn other(packet: &Clientbound) -> Option<Other> {
    Some(match packet {
        Clientbound::PlayerInfoUpdate(_)
        | Clientbound::TabList(_)
        | Clientbound::PlayerInfoRemove(_) => return super::tab::other(packet),
        Clientbound::EntityEvent(e) => Other::Signalled(e.entity_id, e.event_id),
        Clientbound::AddEntity(a) => Other::Spawned {
            id: a.id.0,
            uuid: a.uuid,
            position: (a.x, a.y, a.z),
            kind: a.entity_type.0,
            data: a.data.0,
        },
        Clientbound::EntityPositionSync(s) => {
            let PositionPath::Linear { end } = &s.position else {
                return None;
            };
            Other::Moved {
                id: s.id.0,
                position: (end.x, end.y, end.z),
                rotation: (s.y_rot, s.x_rot),
            }
        }
        // Entities that are no player have their IDs in the upper half.
        Clientbound::SetEntityData(d) if d.id.0 >= 0x4000_0000 => Other::Described {
            id: d.id.0,
            values: d.values.items().to_vec(),
        },
        Clientbound::UpdateAttributes(u) if u.entity.0 >= 0x4000_0000 => Other::Attributed {
            id: u.entity.0,
            values: u
                .attributes
                .iter()
                .map(|a| (a.attribute.0, a.base))
                .collect(),
        },
        Clientbound::SetEntityData(d) => posed(d.id.0, d.values.items()),
        Clientbound::SetPlayerTeam(_) => {
            Other::Teamed(Box::new(crate::tools::testclient::shown::simple(packet)?))
        }
        Clientbound::RemoveEntities(r) => {
            Other::Removed(r.entity_ids.iter().map(|v| v.0).collect())
        }
        Clientbound::SetEntityMotion(m) => Other::Velocity {
            id: m.id.0,
            velocity: m.movement.to_xyz(),
        },
        Clientbound::Explode(e) => Other::Exploded {
            center: (e.center.x, e.center.y, e.center.z),
            radius: e.radius,
            blocks: e.block_count,
        },
        Clientbound::AddEntityMotion(m) => Other::Pushed(m.impulse.to_xyz()),
        Clientbound::SetPassengers(p) => Other::Passengers {
            vehicle: p.vehicle.0,
            riders: p.passengers.iter().map(|v| v.0).collect(),
        },
        Clientbound::MoveVehicle(m) => {
            Other::VehicleMoved((m.position.x, m.position.y, m.position.z))
        }
        Clientbound::SetEntityLink(p) => Other::Linked {
            source: p.source,
            dest: p.dest,
        },
        _ => return gesture(packet),
    })
}

/// What the data of a player shows.
fn posed(id: i32, values: &[(u8, EntityDataValue)]) -> Other {
    let (mut flags, mut pose, mut shoulders) = (0, 0, [0; 2]);
    for (index, value) in values {
        match value {
            EntityDataValue::Byte { value } if *index == 0 => flags = *value,
            EntityDataValue::Pose { value } => pose = *value as u8,
            EntityDataValue::OptionalUnsignedInt { value } if *index == 19 => {
                shoulders[0] = value.0;
            }
            EntityDataValue::OptionalUnsignedInt { value } if *index == 20 => {
                shoulders[1] = value.0;
            }
            _ => {}
        }
    }
    Other::Posed {
        id,
        flags,
        pose,
        shoulders,
    }
}
