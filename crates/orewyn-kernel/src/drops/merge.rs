//! Item stacks that lie together become one.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::Pos;

use super::step::{ITEM, block_of};
use super::{AGELESS, Content, Loose};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Makes one stack of the items of a kind that lie together, as vanilla does: every other
    /// tick for one that moves, every two seconds for one that rests.
    pub(super) fn merge_drops(&mut self, active: &[EntityId]) {
        let mut cells: BTreeMap<(String, Pos), Vec<EntityId>> = BTreeMap::new();
        for &id in active {
            if let Some(e) = self.entities.all.get(&id) {
                let key = (e.world().clone(), block_of(e.position));
                cells.entry(key).or_default().push(id);
            }
        }
        for &id in active {
            let Some(e) = self.entities.all.get(&id) else {
                continue;
            };
            let Some(loose) = &e.loose else { continue };
            // A full stack or an orb joins nothing: many of them cost nothing here.
            let Content::Item(stack) = &loose.content else {
                continue;
            };
            if stack.count >= stack.kind.max_stack {
                continue;
            }
            let resting = e.velocity[0].abs() + e.velocity[2].abs() < 0.01 && e.on_ground;
            if loose.age % if resting { 40 } else { 2 } != 0 {
                continue;
            }
            let (world, [x, y, z]) = (e.world().clone(), block_of(e.position));
            for near in [-1, 0, 1]
                .into_iter()
                .flat_map(|dx| [-1, 0, 1].map(|dz| (dx, dz)))
                .flat_map(|(dx, dz)| [-1, 0, 1].map(|dy| [x + dx, y + dy, z + dz]))
            {
                for &other in cells.get(&(world.clone(), near)).into_iter().flatten() {
                    self.merge(id, other);
                }
            }
        }
    }

    /// Moves the smaller stack into the larger one, when both fit in one and touch.
    fn merge(&mut self, a: EntityId, b: EntityId) {
        let part = |id| {
            let e = self.entities.all.get(&id)?;
            let may_merge = |l: &&Loose| l.age != AGELESS && !l.never_picked_up();
            let loose = e.loose.as_ref().filter(may_merge)?;
            let Content::Item(stack) = &loose.content else {
                return None;
            };
            Some((e.position, stack, loose, &e.values))
        };
        let (Some(one), Some(two)) = (part(a), part(b)) else {
            return;
        };
        let [dx, dy, dz] = [0, 1, 2].map(|i| (one.0[i] - two.0[i]).abs());
        let room = one.1.kind.max_stack;
        // Stacks with different owners, or on which plugins store different values, stay apart.
        let fits = one.1.same_as(two.1)
            && one.2.owner == two.2.owner
            && one.3 == two.3
            && u16::from(one.1.count) + u16::from(two.1.count) <= u16::from(room);
        if a == b || !fits || dx >= ITEM + 0.5 || dz >= ITEM + 0.5 || dy >= ITEM {
            return;
        }
        let (into, from) = if one.1.count >= two.1.count {
            (a, b)
        } else {
            (b, a)
        };
        let count = one.1.count + two.1.count;
        let (age, delay) = (one.2.age.min(two.2.age), one.2.delay.max(two.2.delay));
        self.remove_entity(from);
        self.set_count(into, count);
        if let Some(loose) = self
            .entities
            .all
            .get_mut(&into)
            .and_then(|e| e.loose.as_mut())
        {
            (loose.age, loose.delay) = (age, delay);
        }
    }
}
