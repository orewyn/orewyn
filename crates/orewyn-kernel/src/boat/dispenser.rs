//! The boat that a dispenser puts on water.

use orewyn_shared::world::BoatKind;
use orewyn_shared::world::behaviour::{BlockView, Pos, Side};

use super::float::Sea;
use super::{Boat, WIDTH};
use crate::kernel::chunks::WorldChunks;
use crate::model::item::CustomName;

/// How far out of the middle of the dispenser the boat appears, but for half its width.
const REACH: f64 = 0.5625;
/// How far a dispenser that faces up or down puts it from its middle.
const RISE: f64 = 1.125;

impl WorldChunks {
    /// A dispenser at `from` puts a boat of `kind` on the water in front, or in the air over
    /// it. Returns whether it did.
    pub(crate) fn dispense_boat(
        &mut self,
        from: Pos,
        facing: Side,
        kind: BoatKind,
        name: Option<&CustomName>,
        yaw: f32,
    ) -> bool {
        let front = facing.from(from);
        let Some(physics) = self.providers.physics.clone() else {
            return false;
        };
        let sea = Sea {
            chunks: self,
            physics: &*physics,
        };
        let wet = |pos| physics.water_height(&sea, pos).is_some();
        let lift = if wet(front.into()) {
            1.0
        } else {
            let air = self.state(front).zip(self.registry());
            let air = air.is_some_and(|(id, r)| r.is_air(id));
            if !air || !wet(Side::Down.from(front).into()) {
                return false;
            }
            0.0
        };
        let position = std::array::from_fn(|axis| {
            let step = f64::from(front[axis] - from[axis]);
            let middle = f64::from(from[axis]) + 0.5;
            match axis {
                1 => middle + step * RISE + lift,
                _ => middle + step * (REACH + WIDTH / 2.0),
            }
        });
        self.boats
            .add(Boat::at(kind, position, yaw).with_name(name));
        self.touch(crate::kernel::vehicle::chunk_at(position));
        true
    }
}
