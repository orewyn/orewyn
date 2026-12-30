//! Chest boats as containers, which hoppers fill and empty.

use orewyn_shared::world::physics::Aabb;

use super::{Boats, HEIGHT, WIDTH};
use crate::kernel::inventory::container::Kind;
use crate::kernel::vehicle::chunk_at;

impl Boats {
    /// The oldest chest boat whose box reaches into the block at `[min, max]`.
    pub(crate) fn container_in(&self, [min, max]: [[f64; 3]; 2]) -> Option<(u64, Kind)> {
        let area = Aabb {
            min: min.into(),
            max: max.into(),
        };
        self.around(chunk_at(min))
            .filter_map(|id| {
                let boat = self.all.get(&id)?;
                let body = Aabb::of_entity(boat.position.into(), WIDTH, HEIGHT);
                (boat.kind.has_chest() && body.intersects(&area))
                    .then(|| (id, Kind::Rows(boat.kind.id())))
            })
            .min_by_key(|found| found.0)
    }
}
