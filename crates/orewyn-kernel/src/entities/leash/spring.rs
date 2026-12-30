//! The four leashes by which some hang from a ghast, as vanilla's `Leashable` pulls them: each
//! joins a corner of what hangs to the same corner of the ghast, and pulls once it is longer
//! than the slack.

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The corners of the four leashes, as shares of the width and height of each end.
const CORNERS: [[f64; 3]; 4] = [
    [-0.5, 0.5, 0.5],
    [-0.5, 0.5, -0.5],
    [0.5, 0.5, -0.5],
    [0.5, 0.5, 0.5],
];

/// One end of the four leashes.
struct Frame {
    feet: [f64; 3],
    velocity: [f64; 3],
    width: f64,
    height: f64,
    /// Degrees.
    yaw: f32,
}

impl Frame {
    /// Where the corner is in the world.
    fn corner(&self, [x, y, z]: [f64; 3]) -> [f64; 3] {
        let (sin, cos) = (-f64::from(self.yaw).to_radians()).sin_cos();
        let (x, z) = (x * self.width, z * self.width);
        let turned = [x * cos + z * sin, y * self.height, z * cos - x * sin];
        std::array::from_fn(|a| self.feet[a] + turned[a])
    }
}

impl State {
    /// Whether `mob` hangs from `holder` by four leashes.
    pub(super) fn hangs(&self, mob: EntityId, holder: EntityId) -> bool {
        let kind = self.entities.all.get(&mob).map(|e| e.kind.info());
        let four = kind.is_none_or(|k| {
            k.is_some_and(|k| {
                matches!(
                    k.name,
                    "horse"
                        | "donkey"
                        | "mule"
                        | "skeleton_horse"
                        | "zombie_horse"
                        | "camel"
                        | "camel_husk"
                        | "sniffer"
                )
            })
        });
        four && self.is_ghast(holder)
    }

    /// The speed that the four leashes add to `mob` in this tick, if any of them pulls.
    ///
    /// `ponytail:` they do not turn what hangs, and the ghast is not marked as holding them,
    /// with which a client draws ropes on its harness. Upgrade path: vanilla's angular
    /// momentum, and its metadata flag.
    pub(super) fn spring_pull(
        &self,
        mob: EntityId,
        holder: EntityId,
        slack: f64,
    ) -> Option<[f64; 3]> {
        let (mob, holder) = (self.leash_frame(mob)?, self.leash_frame(holder)?);
        let mut force = [0.0; 3];
        let mut pulls = false;
        for corner in CORNERS {
            let (from, to) = (mob.corner(corner), holder.corner(corner));
            let apart: [f64; 3] = std::array::from_fn(|a| to[a] - from[a]);
            let length = apart.iter().map(|d| d * d).sum::<f64>().sqrt();
            if length < slack {
                continue;
            }
            let stretch: [f64; 3] = apart.map(|d| d / length * (length - slack));
            // One that already moves along is pulled less.
            let along = (0..3).map(|a| mob.velocity[a] * stretch[a]).sum::<f64>() >= 0.0;
            let share = if along { 0.3 } else { 1.0 } / 4.0;
            force = std::array::from_fn(|a| force[a] + stretch[a] * share);
            pulls = true;
        }
        let give = [0.8, 0.2, 0.8];
        pulls.then(|| {
            std::array::from_fn(|a| {
                force[a] * give[a] + (holder.velocity[a] - mob.velocity[a]) * 0.11
            })
        })
    }

    fn leash_frame(&self, id: EntityId) -> Option<Frame> {
        let (width, height) = self.leashable(id)?;
        if let Some(e) = self.entities.all.get(&id) {
            return Some(Frame {
                feet: e.position,
                velocity: e.velocity,
                width,
                height,
                yaw: e.rotation[0],
            });
        }
        let (world, number) = self.tracking.boat_world(id)?;
        let boat = self.chunks.get(&world)?.boats.get(number)?;
        Some(Frame {
            feet: boat.position,
            velocity: boat.velocity,
            width,
            height,
            yaw: boat.yaw,
        })
    }
}
