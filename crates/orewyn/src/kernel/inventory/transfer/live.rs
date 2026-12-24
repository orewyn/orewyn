//! Items in a running instance: furnaces and campfires take up their new contents, viewers
//! see them, and hoppers pick up what lies on them.

use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{Dispensed, Effect, Held, Pos, Side};

use super::{Store, ask, dispense, hopper};
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::react::Reactor;
use crate::kernel::blocks::write::Editor;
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

    fn throw(&mut self, pos: Pos, facing: Side, stack: ItemStack) {
        self.state.throw_from_block(self.world, pos, facing, stack);
    }

    fn effect(&mut self, pos: Pos, effect: Effect) {
        let changed = self.state.blocks.changed.entry(self.world.to_owned());
        changed.or_default().cues.push(Cue::new(pos, effect));
    }

    fn use_item(&mut self, used: &Dispensed<'_>) -> Option<Held> {
        let watched = self.state.watched_changes();
        let chunks = self.state.chunks.get_mut(self.world)?;
        let (reaction, held) = ask(chunks, used)?;
        let changed = self.state.blocks.changed.entry(self.world.to_owned());
        Reactor {
            editor: Editor::new(chunks, changed.or_default()),
            world: self.world,
            actor: None,
            watched,
            deferred: &mut self.state.blocks.deferred,
        }
        .react(reaction);
        Some(held)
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
    /// Gives out the items of the dispensers and droppers whose tick ran.
    pub(crate) fn tick_dispensers(&mut self) {
        let waiting: Vec<(String, Vec<Pos>)> = self
            .chunks
            .iter_mut()
            .map(|(name, c)| (name.clone(), std::mem::take(&mut c.live.dispensing)))
            .filter(|(_, dispensing)| !dispensing.is_empty())
            .collect();
        for (world, dispensing) in waiting {
            for pos in dispensing {
                let items = Arc::clone(&self.inventories.data);
                let mut store = Running {
                    state: self,
                    world: &world,
                    items,
                };
                dispense::dispense(&mut store, pos);
            }
        }
    }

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
