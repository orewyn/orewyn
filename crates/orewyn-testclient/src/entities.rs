//! The entities that the client shows, with their metadata, as it keeps them across packets.

use std::collections::BTreeMap;

use crate::protocol::generated::play::Clientbound;
use crate::protocol::generated::types::{EntityDataValue, PositionPath};
use crate::protocol::{Movement, Uuid};

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::placed::moved;

/// An entity as the client shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct ShownEntity {
    /// Who.
    pub uuid: Uuid,
    /// The entity type ID.
    pub kind: i32,
    /// Type-specific data, such as the side that a frame or painting faces.
    pub data: i32,
    /// Where.
    pub position: (f64, f64, f64),
    /// In degrees, from 0 up to 360.
    pub yaw: f32,
    /// In degrees, from 0 up to 360.
    pub pitch: f32,
    /// The metadata values that the instance sent, by index; defaults are not sent.
    pub metadata: BTreeMap<u8, EntityDataValue>,
}

/// The shown entities by their ID on this client, and where the client itself stands.
#[derive(Debug, Default)]
pub(crate) struct Entities {
    shown: BTreeMap<i32, ShownEntity>,
    /// From the last move that the client or the instance made. The instance states every
    /// position in full.
    pub(crate) own: (f64, f64, f64),
}

impl Entities {
    pub(crate) fn follow(&mut self, packet: &Clientbound) {
        match packet {
            Clientbound::AddEntity(a) => {
                let entity = ShownEntity {
                    uuid: a.uuid,
                    kind: a.entity_type.0,
                    data: a.data.0,
                    position: (a.x, a.y, a.z),
                    yaw: degrees(a.y_rot.0),
                    pitch: degrees(a.x_rot.0),
                    metadata: BTreeMap::new(),
                };
                self.shown.insert(a.id.0, entity);
            }
            Clientbound::PlayerPosition(p) => {
                let at = &p.change.position;
                self.own = (at.x, at.y, at.z);
            }
            Clientbound::SetEntityData(d) => {
                if let Some(entity) = self.shown.get_mut(&d.id.0) {
                    let values = d.values.items().iter();
                    entity.metadata.extend(values.cloned());
                }
            }
            Clientbound::EntityPositionSync(s) => {
                if let (Some(entity), PositionPath::Linear { end }) =
                    (self.shown.get_mut(&s.id.0), &s.position)
                {
                    entity.position = (end.x, end.y, end.z);
                }
            }
            Clientbound::MoveEntityPos(m) => self.shift(m.entity_id.0, &m.delta.movement),
            Clientbound::MoveEntityPosRot(m) => {
                self.shift(m.entity_id.0, &m.delta.movement);
                self.turn(m.entity_id.0, [m.y_rot.0, m.x_rot.0]);
            }
            Clientbound::MoveEntityRot(m) => self.turn(m.entity_id.0, [m.y_rot.0, m.x_rot.0]),
            Clientbound::RemoveEntities(r) => {
                for id in r.entity_ids.iter() {
                    self.shown.remove(&id.0);
                }
            }
            Clientbound::Respawn(_) => self.shown.clear(),
            _ => {}
        }
    }
}

/// The protocol's byte of an angle in degrees.
fn degrees(packed: u8) -> f32 {
    f32::from(packed) * 360.0 / 256.0
}

impl Entities {
    fn turn(&mut self, id: i32, [yaw, pitch]: [u8; 2]) {
        if let Some(entity) = self.shown.get_mut(&id) {
            (entity.yaw, entity.pitch) = (degrees(yaw), degrees(pitch));
        }
    }

    fn shift(&mut self, id: i32, by: &Movement) {
        if let (Some(entity), Movement::Linear(d)) = (self.shown.get_mut(&id), by) {
            entity.position = moved(entity.position, *d);
        }
    }
}

impl TestClient {
    /// The simulation distance that the instance last told the client, after login.
    #[must_use]
    pub fn simulation_distance(&self) -> Option<i32> {
        self.view.simulation
    }

    /// The ticks of the last cooldown that the instance set for an item group, such as
    /// `minecraft:goat_horn`.
    #[must_use]
    pub fn cooldown(&self, group: &str) -> Option<i32> {
        self.view.cooldowns.get(group).copied()
    }

    /// The entities that the client shows now, from every play packet it has read.
    pub fn entities(&self) -> impl Iterator<Item = &ShownEntity> {
        self.entities.shown.values()
    }

    /// The ID on this client of the shown entity of the type `kind`.
    #[must_use]
    pub fn entity_of_kind(&self, kind: i32) -> Option<i32> {
        let mut shown = self.entities.shown.iter();
        shown.find(|(_, e)| e.kind == kind).map(|(id, _)| *id)
    }

    /// Like [`Self::entity_of_kind`], but the one that is nearest to where this client stands.
    #[must_use]
    pub fn nearest_entity_of_kind(&self, kind: i32) -> Option<i32> {
        let own = <[f64; 3]>::from(self.entities.own);
        let far = |e: &ShownEntity| -> f64 {
            let at = <[f64; 3]>::from(e.position);
            at.iter().zip(own).map(|(a, b)| (a - b).powi(2)).sum()
        };
        let shown = self.entities.shown.iter().filter(|(_, e)| e.kind == kind);
        let nearest = shown.min_by(|(_, a), (_, b)| far(a).total_cmp(&far(b)));
        nearest.map(|(id, _)| *id)
    }
}
