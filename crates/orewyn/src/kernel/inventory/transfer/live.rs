//! Items in a running instance: furnaces and campfires take up their new contents, viewers
//! see them, and hoppers pick up what lies on them.

use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

use super::{Store, hopper};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::drops::Content;
use crate::kernel::inventory::container::Kind;
use crate::kernel::tick::State;
use crate::model::item::{ContainerData, ItemData, ItemStack};

/// Half the width of an item entity, which is also half its height.
const ITEM: f64 = 0.125;

struct Running<'a> {
    state: &'a mut State,
    world: &'a str,
    items: Arc<ItemData>,
}

impl Store for Running<'_> {
    fn chunks(&mut self) -> Option<&mut WorldChunks> {
        self.state.chunks.get_mut(self.world)
    }

    fn items(&self) -> Arc<ItemData> {
        Arc::clone(&self.items)
    }

    fn read(&mut self, pos: Pos) -> ContainerData {
        if let Some((kind, _)) = self.state.container_at(self.world, pos) {
            self.state.unpack_loot(self.world, pos, kind);
        }
        self.state.read_container(self.world, pos)
    }

    fn write(&mut self, pos: Pos, kind: Kind, data: &ContainerData) {
        if matches!(kind, Kind::Furnace(_)) {
            self.state.wake_furnace(self.world, pos, data);
        } else {
            self.state.write_container(self.world, pos, kind, data);
        }
        self.state.show_viewers(self.world, pos, None);
    }

    fn pick_up(
        &mut self,
        [x, y, z]: Pos,
        take: &mut dyn FnMut(&mut Self, ItemStack) -> Option<ItemStack>,
    ) -> bool {
        // Vanilla's suck area: from the rim of the bowl to the top of the block above.
        let min = [f64::from(x), f64::from(y) + 11.0 / 16.0, f64::from(z)];
        let max = [f64::from(x) + 1.0, f64::from(y) + 2.0, f64::from(z) + 1.0];
        let lying: Vec<_> = self
            .state
            .entities
            .all
            .iter()
            .filter(|(_, e)| e.world == self.world)
            .filter(|(_, e)| {
                let [ex, ey, ez] = e.position;
                let low = [ex - ITEM, ey, ez - ITEM];
                let high = [ex + ITEM, ey + 2.0 * ITEM, ez + ITEM];
                (0..3).all(|i| low[i] < max[i] && high[i] > min[i])
            })
            .filter_map(|(&id, e)| match &e.loose.as_ref()?.content {
                Content::Item(stack) => Some((id, stack.clone())),
                Content::Orb(_) => None,
            })
            .collect();
        for (id, stack) in lying {
            let count = stack.count;
            match take(self, stack) {
                None => {
                    self.state.remove_entity(id);
                    return true;
                }
                Some(left) if left.count < count => self.state.set_count(id, left.count),
                Some(_) => {}
            }
        }
        false
    }
}

impl State {
    /// Ticks the hoppers that a player keeps active.
    pub(crate) fn tick_hoppers(&mut self) {
        let worlds: Vec<(String, Vec<Pos>)> = self
            .chunks
            .iter()
            .map(|(name, c)| (name.clone(), c.live.hoppers.in_order()))
            .filter(|(_, hoppers)| !hoppers.is_empty())
            .collect();
        for (world, hoppers) in worlds {
            for pos in hoppers {
                let [x, _, z] = pos;
                let loaded = self
                    .chunks
                    .get(&world)
                    .is_some_and(|c| c.full(ChunkPos::of_block(x, z)).is_some());
                if !loaded || !self.parts.in_footprint(&world, x, z) {
                    continue;
                }
                let items = Arc::clone(&self.inventories.data);
                let mut store = Running {
                    state: self,
                    world: &world,
                    items,
                };
                hopper::tick(&mut store, pos);
            }
        }
    }
}
