//! Publishes every leash, which plugins read in the next tick
//! (`host:entities/read.leashes`).

use std::collections::BTreeMap;

use uuid::Uuid;

use super::{KNOT_HEIGHT, KNOT_WIDTH};
use crate::kernel::boat::Boats;
use crate::kernel::combat::narrow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{SeenLeash, SeenLeashEnd};

impl State {
    pub(crate) fn publish_leashes(&self) {
        if !self.worlds.wants::<SeenLeash>() {
            return;
        }
        // ponytail: lists every leash each tick while a plugin imports `leashes`; keep the
        // list as they change once a profile shows it.
        let mut worlds: BTreeMap<String, Vec<SeenLeash>> = BTreeMap::new();
        for (held, holder) in self.leashed() {
            let Some(world) = self.tether(held).map(|t| t.world.into_owned()) else {
                continue;
            };
            let ends = self.seen_end(held).zip(self.seen_end(holder));
            if let Some((held, holder)) = ends {
                let leash = SeenLeash { held, holder };
                worlds.entry(world).or_default().push(leash);
            }
        }
        self.worlds.publish(worlds);
    }

    /// A player, mob, knot or boat as one end of a leash.
    fn seen_end(&self, id: EntityId) -> Option<SeenLeashEnd> {
        if let Some(e) = self.entities.all.get(&id) {
            let size = if self.entities.knots.contains(&id) {
                (KNOT_WIDTH, KNOT_HEIGHT)
            } else {
                self.leashable(id).unwrap_or_default()
            };
            let moves = (e.position, e.velocity);
            let kind = e.kind.info()?.name;
            return Some(end(e.uuid, kind, moves, e.rotation[0], size));
        }
        if let Some(world) = self.members.get(&id) {
            let player = self.holder(id, world)?;
            let yaw = self.activity.positions.get(&id)?.yaw;
            let size = (player.width, player.height);
            let moves = (player.feet, [0.0; 3]);
            return Some(end(self.uuid_of(id)?, "player", moves, yaw, size));
        }
        let (world, number) = self.tracking.boat_world(id)?;
        let boat = self.chunks.get(&world)?.boats.get(number)?;
        Some(end(
            Boats::uuid(&world, number),
            boat.kind.id().trim_start_matches("minecraft:"),
            (boat.position, boat.velocity),
            boat.yaw,
            self.leashable(id)?,
        ))
    }
}

fn end(
    uuid: Uuid,
    kind: &'static str,
    (position, velocity): ([f64; 3], [f64; 3]),
    yaw: f32,
    (width, height): (f64, f64),
) -> SeenLeashEnd {
    SeenLeashEnd {
        uuid: uuid.as_u128(),
        kind,
        position,
        velocity,
        yaw,
        width: narrow(width),
        height: narrow(height),
    }
}
