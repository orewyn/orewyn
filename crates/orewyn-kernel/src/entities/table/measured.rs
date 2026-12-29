//! A table of mobs for the benchmark of the box query (`benches/entity_boxes.rs` of `orewyn`).

use orewyn_shared::world::physics::Aabb;
use uuid::Uuid;

use super::{Entity, Table};
use crate::kernel::entity_tracking::EntityKind;
use crate::kernel::store::EntityId;

/// The entities of a world as the kernel keeps them.
#[derive(Debug, Default)]
pub struct MeasuredEntities(Table);

impl MeasuredEntities {
    /// A zombie at each of `positions`.
    #[must_use]
    pub fn new(positions: impl IntoIterator<Item = [f64; 3]>) -> Self {
        let kind = EntityKind::by_name("zombie").unwrap_or(EntityKind(u16::MAX));
        let mut table = Table::default();
        for (id, position) in (1..).zip(positions) {
            let entity = Entity::new(String::new(), Uuid::nil(), kind, position);
            table.insert(EntityId(id), entity);
        }
        Self(table)
    }

    /// The entities that may touch `area`, as a step asks for them.
    pub fn near(&mut self, area: &Aabb) -> Vec<EntityId> {
        self.0.near(area)
    }

    /// The same from a read of every entity, as the steps did before.
    #[must_use]
    // test surface: the baseline that a benchmark compares `near` with.
    pub fn read_all(&self, area: &Aabb) -> Vec<EntityId> {
        self.0.read_near(area)
    }
}
