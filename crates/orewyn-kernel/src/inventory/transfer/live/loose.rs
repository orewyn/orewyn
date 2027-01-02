//! The loose items that a hopper picks up, and a plugin's move of one into a container.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::physics::Aabb;
use uuid::Uuid;

use super::super::Area;
use super::super::holder::Holder;
use super::super::hopper::received;
use super::Running;
use crate::kernel::drops::Content;
use crate::kernel::inventory::container::Kind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

/// Half the width of an item entity, which is also half its height.
const ITEM: f64 = 0.125;

impl Running<'_> {
    /// The items that lie in the box from `min` to `max`.
    pub(super) fn lying_in(&mut self, [min, max]: Area) -> Vec<(EntityId, ItemStack)> {
        let area = Aabb {
            min: min.into(),
            max: max.into(),
        };
        let all = &mut self.state.entities.all;
        let near = all.close(self.world, &area).into_iter();
        near.filter_map(|id| Some((id, all.get(&id)?)))
            .filter(|(_, e)| {
                let [ex, ey, ez] = e.position;
                let low = [ex - ITEM, ey, ez - ITEM];
                let high = [ex + ITEM, ey + 2.0 * ITEM, ez + ITEM];
                (0..3).all(|i| low[i] < max[i] && high[i] > min[i])
            })
            .filter_map(|(id, e)| match &e.loose.as_ref()?.content {
                Content::Item(stack) => Some((id, stack.clone())),
                Content::Orb(_) => None,
            })
            .collect()
    }
}

impl State {
    /// Moves what fits of the loose item `uuid` into the container at `pos`, as a hopper takes
    /// it: what is left stays lying.
    pub(crate) fn move_loose_into(&mut self, world: &str, uuid: Uuid, pos: Pos) {
        let Some((id, stack)) = self.loose_stack(world, uuid) else {
            return;
        };
        let mut store = self.running(world);
        let Some(mut into) = Holder::at(&mut store, pos) else {
            return;
        };
        let was_empty = into.is_empty();
        let count = stack.count;
        let left = into.add(stack, Side::Up).map_or(0, |s| s.count);
        if left == count {
            return;
        }
        if was_empty && into.kind == Kind::Hopper {
            received(&mut store, pos, false);
        }
        into.save(&mut store);
        store.state.leave_loose(id, left);
    }
}
