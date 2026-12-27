//! Where each shown entity is, which its relative moves build on.

use std::collections::BTreeMap;

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::types::PositionPath;
use crate::protocol::{Angle, Delta, Movement};

use crate::tools::testclient::others::Other;

/// Where each shown entity is, and its `(yaw, pitch)`.
#[derive(Debug, Default)]
pub(crate) struct Placed(BTreeMap<i32, Pose>);

/// A position and `(yaw, pitch)`.
type Pose = ((f64, f64, f64), (f32, f32));

/// Where a relative move takes `position`: vanilla's client adds it in 1/4096 of a block.
pub(crate) fn moved(position: (f64, f64, f64), by: Delta) -> (f64, f64, f64) {
    let axis = |v: f64, d: i16| ((v * 4096.0 + 0.5).floor() + f64::from(d)) / 4096.0;
    (
        axis(position.0, by.x),
        axis(position.1, by.y),
        axis(position.2, by.z),
    )
}

fn degrees(angle: Angle) -> f32 {
    f32::from(angle.0) * 360.0 / 256.0
}

impl Placed {
    fn step(&mut self, id: i32, delta: Option<Delta>, turn: Option<[Angle; 2]>) -> Option<Other> {
        let (position, rotation) = self.0.get_mut(&id)?;
        if let Some(d) = delta {
            *position = moved(*position, d);
        }
        if let Some([yaw, pitch]) = turn {
            *rotation = (degrees(yaw), degrees(pitch));
        }
        Some(Other::Moved {
            id,
            position: *position,
            rotation: *rotation,
        })
    }

    /// The moves that need what was seen before.
    pub(crate) fn follow(&mut self, packet: &Clientbound) -> Option<Other> {
        let linear = |m: &Movement| match m {
            Movement::Linear(d) => Some(*d),
            Movement::Stepped { .. } => None,
        };
        match packet {
            Clientbound::AddEntity(a) => {
                let rotation = (degrees(a.y_rot), degrees(a.x_rot));
                self.0.insert(a.id.0, ((a.x, a.y, a.z), rotation));
                None
            }
            Clientbound::MoveEntityPos(m) => {
                self.step(m.entity_id.0, linear(&m.delta.movement), None)
            }
            Clientbound::MoveEntityPosRot(m) => {
                let turn = [m.y_rot, m.x_rot];
                self.step(m.entity_id.0, linear(&m.delta.movement), Some(turn))
            }
            Clientbound::MoveEntityRot(m) => {
                self.step(m.entity_id.0, None, Some([m.y_rot, m.x_rot]))
            }
            Clientbound::EntityPositionSync(s) => {
                let PositionPath::Linear { end } = &s.position else {
                    return None;
                };
                let moved = ((end.x, end.y, end.z), (s.y_rot, s.x_rot));
                self.0.insert(s.id.0, moved);
                None
            }
            _ => None,
        }
    }
}
