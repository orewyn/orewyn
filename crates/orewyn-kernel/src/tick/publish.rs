//! What plugins read of the players, brought up to date: all of them once a tick, and
//! before each post those that changed since the last time
//! ([ADR-3779](../../../../docs/adr/ADR-3779-a-post-publishes-the-players-that-changed.md)).

use std::collections::BTreeSet;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Stance;

impl State {
    /// Tells what reads the number of the tick that a new one began.
    pub(super) fn enter_tick(&mut self) {
        self.worlds.set_timer_tick(self.tick);
        // What is left of a cooldown is less now, and a post of this tick publishes it.
        self.melee.note_cooling();
    }

    /// Publishes every player, at the start of a tick: what the time alone changes, as
    /// what is left of a cooldown, is published then.
    pub(super) fn publish_players(&mut self) {
        for &entity in self.bodies.keys() {
            self.publish_stance(entity);
        }
        self.publish_inventories();
        self.take_touched();
    }

    /// Publishes the players who changed since the last publication.
    pub(super) fn publish_touched_players(&mut self) {
        let mut touched = self.take_touched();
        // ponytail: every rider is looked at, as its vehicle moves without the rider
        // changing; note the riders of the vehicles that moved when rides cost in a post.
        touched.extend(self.entities.riding.seated());
        for &entity in &touched {
            self.publish_stance(entity);
        }
        self.publish_inventories_of(&touched);
        #[cfg(debug_assertions)]
        self.check_published();
        // What publishing wrote to the rows is no news.
        self.worlds.take_touched(&mut BTreeSet::new());
    }

    /// The players, and others, whose rows were handed out to be changed since the last
    /// call.
    fn take_touched(&mut self) -> BTreeSet<EntityId> {
        let mut touched = BTreeSet::new();
        let into = &mut touched;
        self.bodies.take_touched(into);
        self.activity.positions.take_touched(into);
        self.inventories.players.take_touched(into);
        self.melee.fighters.take_touched(into);
        self.rest.take_touched(into);
        self.cameras.take_touched(into);
        self.entities.riding.take_touched(into);
        self.projectiles.take_touched(into);
        self.tracking.take_touched(into);
        self.worlds.take_touched(into);
        touched
    }

    /// A debug build compares with a full pass: none finds a change.
    #[cfg(debug_assertions)]
    fn check_published(&self) {
        for &entity in self.bodies.keys() {
            let changed = self.publish_stance(entity);
            debug_assert!(!changed, "the body of a player that no change noted");
        }
        let changed = self.publish_inventories();
        debug_assert!(!changed, "an inventory that no change noted");
    }

    /// Lets plugins read what the body of a player does and how it is. Returns whether
    /// that changed.
    pub(super) fn publish_stance(&self, entity: EntityId) -> bool {
        let Some(body) = self.bodies.get(&entity) else {
            return false;
        };
        let Some(row_uuid) = self.worlds.with_row(entity, |row| row.uuid) else {
            return false;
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
        if changed != Some(true) {
            return false;
        }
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
        true
    }
}
