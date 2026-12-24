//! The engine's [`Host`] over the level of the kernel.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::behaviour::{
    BlockLevel, Effect, Moving, Pos, Pressing, Pushing, Side, TorchToggles, TouchBox,
};
use orewyn_shared::world::ticks::TickPriority;

use super::RedstoneLive;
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

/// The engine's direction for a side.
pub(super) fn direction(side: Side) -> Direction {
    match side {
        Side::Down => Direction::Down,
        Side::Up => Direction::Up,
        Side::North => Direction::North,
        Side::South => Direction::South,
        Side::West => Direction::West,
        Side::East => Direction::East,
    }
}

fn side(dir: Direction) -> Side {
    match dir {
        Direction::Down => Side::Down,
        Direction::Up => Side::Up,
        Direction::North => Side::North,
        Direction::South => Side::South,
        Direction::West => Side::West,
        Direction::East => Side::East,
    }
}

/// The horizontal direction that a player with `yaw` degrees looks in.
pub(super) fn facing(yaw: f32) -> Direction {
    let yaw = yaw.rem_euclid(360.0);
    if (45.0..135.0).contains(&yaw) {
        Direction::West
    } else if (135.0..225.0).contains(&yaw) {
        Direction::North
    } else if (225.0..315.0).contains(&yaw) {
        Direction::East
    } else {
        Direction::South
    }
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

    fn dried(&self, state: u32) -> u32 {
        self.level.dried(state)
    }

    fn set_state(&mut self, pos: BlockPos, state: u32, flags: Flags) {
        self.level.set(side_of(pos), state, flags);
    }

    fn dispense(&mut self, pos: BlockPos) {
        self.level.dispense(side_of(pos));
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
        let state = Host::state(self, pos);
        let level = || self.level.container_signal(side_of(pos));
        self.live.analog(state).signal().or_else(level)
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

    // ponytail: no TNT entity yet, so TNT stays. Upgrade path: the explosions of milestone 0.3.
    fn prime_tnt(&mut self, _pos: BlockPos) -> bool {
        false
    }
}
