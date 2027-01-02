//! Items in a running instance: furnaces and campfires take up their new contents, viewers
//! see them, and hoppers pick up what lies on them.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{DispenseAnswer, Dispensed, Effect, Flags, Held, Pos, Side};
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::ticks::Reaction;

use super::ask::ask;
use super::{Area, Store, dispense, jukebox};
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::react::Reactor;
use crate::kernel::blocks::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::drops::Content;
use crate::kernel::inventory::Holding;
use crate::kernel::inventory::container::Kind;
use crate::kernel::tick::State;
use crate::model::SoundCategory;
use crate::model::item::ItemEntity;
use crate::model::item::{ContainerData, ItemData, ItemStack, Made};

/// Half the width of an item entity, which is also half its height.
const ITEM: f64 = 0.125;

mod carts;
mod loose;
mod state;
mod ticks;

struct Running<'a> {
    state: &'a mut State,
    world: &'a str,
    items: Arc<ItemData>,
}

impl State {
    fn running<'a>(&'a mut self, world: &'a str) -> Running<'a> {
        let items = Arc::clone(&self.inventories.data);
        Running {
            state: self,
            world,
            items,
        }
    }
}

impl Store for Running<'_> {
    fn chunks(&mut self) -> Option<&mut WorldChunks> {
        self.state.chunks.get_mut(self.world)
    }

    fn items(&self) -> Arc<ItemData> {
        Arc::clone(&self.items)
    }

    fn claimed(&mut self, pos: Pos) -> bool {
        self.state.claimed_station(self.world, pos)
    }

    fn plugin_craft(&mut self, slots: &[Option<ItemStack>]) -> Option<Made> {
        self.state.plugin_craft(self.world, slots, 3)
    }

    fn claimed_dispense(&mut self, front: Pos, facing: Side, item: &str) -> Option<DispenseAnswer> {
        let facing = facing as u8;
        self.state.dispense_claimed(self.world, front, facing, item)
    }

    fn claimed_compost(&mut self, pos: Pos, item: &str) -> Option<bool> {
        self.state.compost_claimed(self.world, pos, item)
    }

    fn read_block(&mut self, pos: Pos) -> ContainerData {
        if let Some((kind, _)) = self.state.container_at(self.world, pos) {
            self.state.unpack_loot(self.world, pos, kind, None);
        }
        self.state.read_container(self.world, pos)
    }

    fn unpack_vehicle(&mut self, held: Holding) {
        self.state.unpack_vehicle_loot(self.world, held, None);
    }

    fn vehicle_changed(&mut self, held: Holding) {
        self.state.show_vehicle_viewers(self.world, held, None);
    }

    fn write_block(&mut self, pos: Pos, kind: Kind, data: &ContainerData) {
        self.state.put_contents(self.world, pos, kind, data);
        self.state.show_viewers(self.world, pos, None);
        if kind == Kind::Jukebox {
            jukebox::written(self, pos, data);
        }
    }

    fn made(&mut self, stack: &ItemStack) {
        self.state
            .made_flow(stack, crate::kernel::item_flow::Cause::Crafted);
    }

    fn throw(&mut self, pos: Pos, facing: Side, stack: ItemStack) {
        self.state.throw_from_block(self.world, pos, facing, stack);
    }

    fn shoot(&mut self, pos: Pos, facing: Side, stack: &ItemStack) -> bool {
        self.state.dispense_shot(self.world, pos, facing, stack)
    }

    fn spawn_mob(&mut self, kind: &str, at: [f64; 3], yaw: f32, data: Option<&ItemEntity>) -> bool {
        self.state.spawn_from_item(self.world, kind, at, yaw, data)
    }

    fn prime(&mut self, pos: Pos) -> bool {
        self.state.dispense_tnt(self.world, pos)
    }

    fn build(&mut self, pos: Pos, facing: Side, stack: &ItemStack) -> bool {
        self.state.dispense_head(self.world, pos, facing, stack)
    }

    fn shear(&mut self, pos: Pos) -> bool {
        self.state.shear_mobs(self.world, pos)
    }

    fn brush(&mut self, pos: Pos) -> Option<u32> {
        self.state.brush_mobs(self.world, pos)
    }

    fn load_chest(&mut self, pos: Pos) -> bool {
        self.state.chest_mob(self.world, pos)
    }

    fn occupied(&mut self, pos: Pos) -> bool {
        self.state.body_in(self.world, pos)
    }

    fn equip(&mut self, pos: Pos, stack: &ItemStack) -> bool {
        self.state.dress_player(self.world, pos, stack)
            || self.state.dress_mob(self.world, pos, stack)
            || dispense::dress_stand(self, pos, stack)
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
        if used.item == "minecraft:bone_meal" {
            let front = used.facing.from(used.from);
            if let Some(taken) = self.state.meal_claimed(self.world, front) {
                return taken.then_some(Held::UseOne);
            }
        }
        let (mut reaction, held) = ask(self.state.chunks.get_mut(self.world)?, used)?;
        reaction.release_with(used.components);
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
        let area = Aabb {
            min: min.into(),
            max: max.into(),
        };
        let all = &mut self.state.entities.all;
        let near = all.close(self.world, &area).into_iter();
        let lying: Vec<_> = near
            .filter_map(|id| Some((id, all.get(&id)?)))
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
