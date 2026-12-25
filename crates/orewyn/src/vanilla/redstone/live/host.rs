//! The engine's [`Host`] over the level of the kernel.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::behaviour::{
    BlockLevel, Effect, Moving, Pos, Pressing, Pushing, TorchToggles, TouchBox,
};
use orewyn_shared::world::ticks::TickPriority;

use super::RedstoneLive;
use super::sides::side;
use crate::vanilla::redstone::{BlockId, Direction, Entities, Flags, Host, Noise, Support};

/// A level seen as the engine's host, for the length of one hook.
pub(super) struct LevelHost<'a> {
    pub level: &'a mut dyn BlockLevel,
    pub live: &'a RedstoneLive,
}

/// The engine's position as the level's.
pub(super) fn side_of(pos: BlockPos) -> Pos {
    [pos.x, pos.y, pos.z]
}

/// The level's position as the engine's.
pub(super) fn block_pos([x, y, z]: Pos) -> BlockPos {
    BlockPos { x, y, z }
}

impl Host for LevelHost<'_> {
    fn state(&self, pos: BlockPos) -> u32 {
        self.level
            .state(side_of(pos))
            .unwrap_or(self.live.engine.air)
    }

    fn loaded(&self, pos: BlockPos) -> bool {
        self.level.state(side_of(pos)).is_some()
    }

    fn daylight(&self, pos: BlockPos) -> (i32, f32) {
        let sky = self.level.light(side_of(pos)).map_or(0, |(sky, _)| sky);
        let darken = i32::from(self.level.sky_darken());
        (i32::from(sky) - darken, self.level.sun_angle())
    }

    fn dried(&self, state: u32) -> u32 {
        self.level.dried(state)
    }

    fn set_state(&mut self, pos: BlockPos, state: u32, flags: Flags) {
        self.level.set(side_of(pos), state, flags);
    }

    fn dispense(&mut self, pos: BlockPos) {
        self.level.dispense(side_of(pos));
    }

    fn structure_input(&mut self, pos: BlockPos, powered: bool) {
        self.level.structure_input(side_of(pos), powered);
    }

    fn destroy(&mut self, pos: BlockPos) {
        self.level.destroy(side_of(pos));
    }

    fn update_neighbors(&mut self, pos: BlockPos, source: BlockId) {
        self.level.update_neighbours(side_of(pos), source.0, None);
    }

    fn update_neighbors_except(&mut self, pos: BlockPos, source: BlockId, except: Direction) {
        self.level
            .update_neighbours(side_of(pos), source.0, Some(side(except)));
    }

    fn neighbor_changed(&mut self, pos: BlockPos, source: BlockId) {
        self.level.notify(side_of(pos), source.0);
    }

    fn shape_update(&mut self, pos: BlockPos, dir: Direction, _neighbor: BlockPos) {
        self.level.shape_update(side_of(pos), side(dir));
    }

    fn schedule_tick(&mut self, pos: BlockPos, block: BlockId, delay: u32, priority: TickPriority) {
        // The block at the position may not be the one yet: a piston's block that arrives
        // asks while the moving block is still there.
        self.level
            .schedule_tick(side_of(pos), block.0, delay, priority);
    }

    fn will_tick_this_tick(&self, pos: BlockPos, _: BlockId) -> bool {
        self.level.will_tick(side_of(pos))
    }

    fn has_scheduled_tick(&self, pos: BlockPos, block: BlockId) -> bool {
        self.level.has_tick(side_of(pos), block.0)
    }

    fn game_time(&self) -> u64 {
        self.level.game_time()
    }

    fn torch_toggles(&mut self) -> &mut TorchToggles {
        self.level.torch_toggles()
    }

    fn is_conductor(&self, _pos: BlockPos, state: u32) -> bool {
        self.live.shape(state).conductor
    }

    fn is_face_sturdy(&self, pos: BlockPos, face: Direction, support: Support) -> bool {
        let row = match support {
            Support::Full => 0,
            Support::Rigid => 1,
            Support::Center => 2,
        };
        let face = Direction::ALL.iter().position(|d| *d == face).unwrap_or(0);
        self.live.shape(Host::state(self, pos)).sturdy & (1 << (row * 6 + face)) != 0
    }

    fn container_signal(&self, pos: BlockPos, _face: Direction) -> Option<u8> {
        // The level knows what a container or the cart on a detector rail holds.
        let level = self.level.container_signal(side_of(pos));
        level.or_else(|| self.live.analog(Host::state(self, pos)).signal())
    }

    fn output_changed(&mut self, pos: BlockPos) {
        let source = self.live.engine.block_of(Host::state(self, pos));
        self.live.tell_comparators(self.level, pos, source);
    }

    // ponytail: no item frames yet. Upgrade path: the item frame entities of milestone 0.3.
    fn frame_signal(&self, _pos: BlockPos, _facing: Direction) -> Option<u8> {
        None
    }

    fn noise(&mut self, pos: BlockPos, noise: Noise) {
        if let Some(effect) = self.live.noise(noise) {
            self.level.play(side_of(pos), effect);
        }
    }

    fn instrument(&self, state: u32) -> u8 {
        self.live.shape(state).instrument
    }

    fn openers(&self, pos: BlockPos) -> u32 {
        self.level.openers(side_of(pos))
    }

    fn test_powered(&self, pos: BlockPos) -> bool {
        self.level.test_powered(side_of(pos))
    }

    fn test_input(&mut self, pos: BlockPos, powered: bool) {
        self.level.test_input(side_of(pos), powered);
    }

    fn playing(&self, pos: BlockPos) -> bool {
        self.level.playing(side_of(pos))
    }

    fn comparator_output(&self, pos: BlockPos) -> u8 {
        self.level.comparator_output(side_of(pos))
    }

    fn set_comparator_output(&mut self, pos: BlockPos, output: u8) {
        self.level.set_comparator_output(side_of(pos), output);
    }

    fn entity_count(&self, pos: BlockPos, area: TouchBox, kind: Entities) -> u32 {
        let kind = match kind {
            Entities::All => Pressing::All,
            Entities::Living => Pressing::Living,
            Entities::Arrows => Pressing::Arrows,
            Entities::Minecarts => Pressing::Minecarts,
            Entities::Standing => Pressing::Standing,
        };
        self.level.entities_on(side_of(pos), area, kind)
    }

    fn pushing(&self, state: u32) -> Pushing {
        self.live.shape(state).pushing
    }

    // ponytail: pistons ignore the world border. Upgrade path: the border of the world in
    // [`BlockLevel`].
    fn within_border(&self, _pos: BlockPos) -> bool {
        true
    }

    fn height(&self) -> (i32, i32) {
        self.level.height()
    }

    fn shaped(&mut self, pos: BlockPos, state: u32) -> u32 {
        self.level.shaped(side_of(pos), state)
    }

    fn drop_resources(&mut self, pos: BlockPos, state: u32) {
        self.level.drop_resources(side_of(pos), state);
    }

    fn block_event(&mut self, pos: BlockPos, block: BlockId, id: u8, param: u8) {
        self.level.block_event(side_of(pos), block.0, id, param);
    }

    fn in_tick(&self) -> bool {
        self.level.in_tick()
    }

    fn moving(&self, pos: BlockPos) -> Option<Moving> {
        self.level.moving(side_of(pos))
    }

    fn set_moving(&mut self, pos: BlockPos, moving: Moving) {
        self.level.set_moving(side_of(pos), moving);
    }

    fn remove_moving(&mut self, pos: BlockPos) {
        self.level.remove_moving(side_of(pos));
    }

    fn push_entities(&mut self, pos: BlockPos, moving: &Moving, progress: f32) {
        self.level.push_entities(side_of(pos), moving, progress);
    }

    fn piston_sound(&mut self, pos: BlockPos, extends: bool) {
        if let Some(pistons) = self.live.pistons {
            let [extend, contract] = pistons.sounds;
            let sound = if extends { extend } else { contract };
            self.level.play(side_of(pos), Effect::Sound(sound));
        }
    }

    fn prime_tnt(&mut self, pos: BlockPos) -> bool {
        self.level.prime_tnt(side_of(pos))
    }
}
