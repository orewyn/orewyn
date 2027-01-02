//! What plugins read of each player's body, as of the start of the tick.

use crate::kernel::tick::State;
use crate::model::Stance;

impl State {
    /// Lets plugins read what each player's body does and how it is.
    pub(super) fn publish_stances(&self) {
        for (&entity, body) in &self.bodies {
            let Some(row_uuid) = self.worlds.with_row(entity, |row| row.uuid) else {
                continue;
            };
            let vitals = self.vitals_of(entity);
            let stance = Stance {
                hand: self.used_hand(entity),
                ..body.stance
            };
            let ride = self.ride_of(entity);
            let camera = self.cameras.get(&entity).map(|c| c.target);
            let at = self.activity.positions.get(&entity);
            let position = at.map_or([0.0; 3], |p| [p.x, p.y, p.z]);
            let rotation = at.map_or([0.0, 0.0], |p| [p.yaw, p.pitch]);
            let respawn = self.rest.respawn_point(entity);
            let waypoint = self.waypoint_of(entity);
            let uuid = if row_uuid.is_nil() {
                self.uuid_of(entity).unwrap_or_default()
            } else {
                row_uuid
            };
            let shoulders = self.saved_shoulders(entity);
            let changed = self.worlds.with_row(entity, |row| {
                row.uuid != uuid
                    || row.stance != stance
                    || row.position.map(f64::to_bits) != position.map(f64::to_bits)
                    || row.rotation.map(f32::to_bits) != rotation.map(f32::to_bits)
                    || row.vitals != vitals
                    || row.ride != ride
                    || row.camera != camera
                    || row.respawn.as_ref() != respawn
                    || row.waypoint != waypoint
                    || row.shoulders != shoulders
            });
            if changed == Some(true) {
                self.worlds.set_client(entity, |row| {
                    row.uuid = uuid;
                    row.stance = stance;
                    row.position = position;
                    row.rotation = rotation;
                    row.vitals = vitals;
                    row.ride.clone_from(&ride);
                    row.camera = camera;
                    row.respawn = respawn.cloned();
                    row.waypoint = waypoint;
                    row.shoulders.clone_from(&shoulders);
                });
            }
        }
    }
}
