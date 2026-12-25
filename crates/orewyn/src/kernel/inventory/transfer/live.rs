//! Items in a running instance: furnaces and campfires take up their new contents, viewers
//! see them, and hoppers pick up what lies on them.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{Dispensed, Effect, Flags, Held, Pos, Side};
use orewyn_shared::world::ticks::Reaction;

use super::{Area, Store, ask, craft, dispense, jukebox};
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::react::Reactor;
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::drops::Content;
use crate::kernel::inventory::container::Kind;
use crate::kernel::tick::State;
use crate::model::SoundCategory;
use crate::model::item::{ContainerData, ItemData, ItemStack};

/// Half the width of an item entity, which is also half its height.
const ITEM: f64 = 0.125;

mod carts;
mod ticks;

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

    fn read_block(&mut self, pos: Pos) -> ContainerData {
        if let Some((kind, _)) = self.state.container_at(self.world, pos) {
            self.state.unpack_loot(self.world, pos, kind);
        }
        self.state.read_container(self.world, pos)
    }

    fn unpack_cart(&mut self, cart: u64) {
        self.state.unpack_cart_loot(self.world, cart);
    }

    fn cart_changed(&mut self, cart: u64) {
        self.state.show_cart_viewers(self.world, cart, None);
    }

    fn write_block(&mut self, pos: Pos, kind: Kind, data: &ContainerData) {
        self.state.put_contents(self.world, pos, kind, data);
        self.state.show_viewers(self.world, pos, None);
        if kind == Kind::Jukebox {
            jukebox::written(self, pos, data);
        }
    }

    fn throw(&mut self, pos: Pos, facing: Side, stack: ItemStack) {
        self.state.throw_from_block(self.world, pos, facing, stack);
    }

    fn shoot(&mut self, pos: Pos, facing: Side, stack: &ItemStack) -> bool {
        self.state.dispense_shot(self.world, pos, facing, stack)
    }

    fn spawn_mob(&mut self, kind: &str, at: [f64; 3], yaw: f32) -> bool {
        self.state.spawn_from_egg(self.world, kind, at, yaw)
    }

    fn prime(&mut self, pos: Pos) -> bool {
        self.state.dispense_tnt(self.world, pos)
    }

    fn occupied(&mut self, pos: Pos) -> bool {
        self.state.body_in(self.world, pos)
    }

    fn equip(&mut self, pos: Pos, stack: &ItemStack) -> bool {
        self.state.dress_player(self.world, pos, stack) || dispense::dress_stand(self, pos, stack)
    }

    fn dressed(&mut self, stand: [u8; 16], slot: usize, worn: &[u8]) {
        self.state.stand_dressed(self.world, stand, slot, worn);
    }

    fn equip_sound(&mut self, at: [f64; 3], name: &str, player: bool) {
        self.state.equip_sound(self.world, at, name, player);
    }

    fn sound(&mut self, at: [f64; 3], name: &str, volume: f32, pitch: f32) {
        let category = SoundCategory::Block;
        self.state
            .sound_near(self.world, at, name, category, (volume, pitch));
    }

    fn block_entity_written(&mut self, pos: Pos) {
        self.state.block_entity_written(self.world, pos);
    }

    fn set_record(&mut self, pos: Pos, state: u32) {
        self.state.write_blocks(self.world, &[(pos, state)], true);
    }

    fn signal_changed(&mut self, pos: Pos) {
        let changed = self.state.blocks.changed.entry(self.world.to_owned());
        if let Some(chunks) = self.state.chunks.get_mut(self.world) {
            Editor::new(chunks, changed.or_default()).notify(pos);
        }
    }

    fn set_state(&mut self, pos: Pos, state: u32) {
        let changed = self.state.blocks.changed.entry(self.world.to_owned());
        if let Some(chunks) = self.state.chunks.get_mut(self.world) {
            Editor::new(chunks, changed.or_default()).change(pos, state, Flags::SHAPES);
        }
    }

    fn effect(&mut self, pos: Pos, effect: Effect) {
        let changed = self.state.blocks.changed.entry(self.world.to_owned());
        changed.or_default().cues.push(Cue::new(pos, effect));
    }

    fn use_item(&mut self, used: &Dispensed<'_>) -> Option<Held> {
        let (reaction, held) = ask(self.state.chunks.get_mut(self.world)?, used)?;
        self.react(reaction);
        Some(held)
    }

    fn react(&mut self, reaction: Reaction) {
        let watched = self.state.watched_changes();
        let Some(chunks) = self.state.chunks.get_mut(self.world) else {
            return;
        };
        let changed = self.state.blocks.changed.entry(self.world.to_owned());
        Reactor {
            editor: Editor::new(chunks, changed.or_default()),
            world: self.world,
            actor: None,
            watched,
            deferred: &mut self.state.blocks.deferred,
        }
        .react(reaction);
    }

    fn pick_up(
        &mut self,
        [min, max]: Area,
        take: &mut dyn FnMut(&mut Self, ItemStack) -> Option<ItemStack>,
    ) -> bool {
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
    /// Takes up a hopper, or a crafter that was saved while it showed a craft.
    pub(crate) fn wake_transfer(&mut self, world: &str, pos: Pos) {
        let kind = self.container_at(world, pos).map(|c| c.0);
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        match kind {
            Some(Kind::Hopper) => chunks.live.hoppers.add(pos),
            Some(Kind::Crafter) if craft::crafting(chunks, pos) => {
                chunks.live.crafting.insert(pos, 1);
            }
            Some(Kind::Jukebox) => self.wake_jukebox(world, pos),
            _ => {}
        }
    }

    /// Does to the blocks what a dispenser would with `used`, where they take it.
    pub(crate) fn use_on_blocks(&mut self, world: &str, used: &Dispensed<'_>) {
        let items = Arc::clone(&self.inventories.data);
        let mut store = Running {
            state: self,
            world,
            items,
        };
        store.use_item(used);
    }

    /// Gives out the items of the dispensers, droppers and crafters whose tick ran.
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
        let crafting: Vec<String> = self
            .chunks
            .iter()
            .filter(|(_, c)| !c.live.crafting.is_empty())
            .map(|(name, _)| name.clone())
            .collect();
        for world in crafting {
            let items = Arc::clone(&self.inventories.data);
            craft::cool_down(&mut Running {
                state: self,
                world: &world,
                items,
            });
        }
    }
}
