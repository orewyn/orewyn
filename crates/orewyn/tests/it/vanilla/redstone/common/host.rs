//! The [`Host`] of the engine.
//!
//! `ponytail:` no item frames and no arrows, so no case covers them. Upgrade path: add them to
//! the case format and the oracle with the entities of 0.3.0.

use orewyn::vanilla::redstone::{
    BlockId, Direction, Entities, Flags, Host, Moving, Noise, Pushing, Support, TickPriority,
    TorchToggles,
};
use orewyn_shared::world::BlockPos;
use orewyn_shared::world::behaviour::TouchBox;
use std::rc::Rc;

use super::World;

impl Host for World {
    // No case with a daylight detector runs here: the world has no light.
    fn daylight(&self, _pos: BlockPos) -> (i32, f32) {
        (0, 0.0)
    }

    fn state(&self, pos: BlockPos) -> u32 {
        self.state_at(pos)
    }

    fn set_state(&mut self, pos: BlockPos, state: u32, flags: Flags) {
        self.write(pos, state, flags);
    }

    fn destroy(&mut self, pos: BlockPos) {
        self.write(pos, 0, Flags::ALL);
    }

    fn update_neighbors(&mut self, pos: BlockPos, source: BlockId) {
        self.add_multi(pos, source, None);
    }

    fn update_neighbors_except(&mut self, pos: BlockPos, source: BlockId, except: Direction) {
        self.add_multi(pos, source, Some(except));
    }

    fn neighbor_changed(&mut self, pos: BlockPos, source: BlockId) {
        self.add_simple(pos, source);
    }

    fn shape_update(&mut self, pos: BlockPos, dir: Direction, _neighbor: BlockPos) {
        self.add_shape(pos, dir);
    }

    fn schedule_tick(&mut self, pos: BlockPos, block: BlockId, delay: u32, priority: TickPriority) {
        if self.scheduled.insert((pos, block)) {
            self.order += 1;
            let due = (self.time + u64::from(delay), priority, self.order);
            self.queue.insert(due, (pos, block));
        }
    }

    fn will_tick_this_tick(&self, pos: BlockPos, block: BlockId) -> bool {
        self.running.contains(&(pos, block))
    }

    fn has_scheduled_tick(&self, pos: BlockPos, block: BlockId) -> bool {
        self.scheduled.contains(&(pos, block))
    }

    fn game_time(&self) -> u64 {
        self.time
    }

    fn torch_toggles(&mut self) -> &mut TorchToggles {
        &mut self.toggles
    }

    fn is_conductor(&self, _pos: BlockPos, state: u32) -> bool {
        self.fact_of(state).conductor
    }

    fn is_face_sturdy(&self, pos: BlockPos, face: Direction, support: Support) -> bool {
        let row = match support {
            Support::Full => 0,
            Support::Rigid => 1,
            Support::Center => 2,
        };
        let face = Direction::ALL.iter().position(|d| *d == face).unwrap();
        self.fact(pos).sturdy & (1 << (row * 6 + face)) != 0
    }

    fn container_signal(&self, pos: BlockPos, _face: Direction) -> Option<u8> {
        self.fact(pos).analog
    }

    fn frame_signal(&self, _pos: BlockPos, _facing: Direction) -> Option<u8> {
        None
    }

    fn noise(&mut self, _pos: BlockPos, _noise: Noise) {}

    fn instrument(&self, state: u32) -> u8 {
        self.fact_of(state).instrument
    }

    fn openers(&self, _pos: BlockPos) -> u32 {
        0
    }

    fn playing(&self, _pos: BlockPos) -> bool {
        false
    }

    fn comparator_output(&self, pos: BlockPos) -> u8 {
        self.comparator_at(pos)
    }

    fn set_comparator_output(&mut self, pos: BlockPos, output: u8) {
        self.comparators.insert(pos, output);
    }

    fn entity_count(&self, pos: BlockPos, _: TouchBox, kind: Entities) -> u32 {
        match kind {
            Entities::Arrows | Entities::Standing => 0,
            Entities::Living => self.entities.get(&pos).copied().unwrap_or(0),
            Entities::Minecarts => u32::from(self.carts.contains(&pos)),
            Entities::All => {
                let others = self.entities.get(&pos).copied().unwrap_or(0);
                others + u32::from(self.carts.contains(&pos))
            }
        }
    }

    fn pushing(&self, state: u32) -> Pushing {
        self.fact_of(state).pushing
    }

    fn within_border(&self, _pos: BlockPos) -> bool {
        true
    }

    fn loaded(&self, _pos: BlockPos) -> bool {
        true
    }

    fn dried(&self, state: u32) -> u32 {
        self.registry.dried(state)
    }

    fn height(&self) -> (i32, i32) {
        (-64, 319)
    }

    fn shaped(&mut self, pos: BlockPos, state: u32) -> u32 {
        let engine = Rc::clone(&self.engine);
        Direction::SHAPE_ORDER
            .into_iter()
            .fold(state, |state, dir| {
                engine.update_shape(self, pos, state, dir)
            })
    }

    fn drop_resources(&mut self, _pos: BlockPos, _state: u32) {}

    fn block_event(&mut self, pos: BlockPos, block: BlockId, id: u8, param: u8) {
        self.pistons.queue((pos, block, id, param));
    }

    fn in_tick(&self) -> bool {
        self.pistons.in_tick
    }

    fn moving(&self, pos: BlockPos) -> Option<Moving> {
        self.pistons.get(pos)
    }

    fn set_moving(&mut self, pos: BlockPos, moving: Moving) {
        self.pistons.set(pos, moving);
    }

    fn remove_moving(&mut self, pos: BlockPos) {
        self.pistons.remove(pos);
    }

    fn push_entities(&mut self, _pos: BlockPos, _moving: &Moving, _progress: f32) {}

    fn piston_sound(&mut self, _pos: BlockPos, _extends: bool) {}

    fn prime_tnt(&mut self, _pos: BlockPos) -> bool {
        true
    }
}
