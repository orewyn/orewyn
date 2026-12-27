//! What blocks throw out: dispensers, droppers and jukeboxes, and what a fishing rod flings.

use orewyn_shared::world::behaviour::{Pos, Side};

use super::{BLOCK_DELAY, Content, Loose, unit};
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

impl State {
    /// Puts an item on its way at `velocity`, to be picked up at once.
    pub(crate) fn fling_item(
        &mut self,
        world: &str,
        position: [f64; 3],
        velocity: [f64; 3],
        stack: ItemStack,
    ) {
        self.spawn_item(world, position, velocity, stack, 0);
    }

    /// Puts an item on its way at `velocity`, which players pick up after `delay` ticks.
    pub(crate) fn spawn_item(
        &mut self,
        world: &str,
        position: [f64; 3],
        velocity: [f64; 3],
        stack: ItemStack,
        delay: u32,
    ) {
        let loose = Loose {
            content: Content::Item(stack),
            age: 0,
            delay,
        };
        self.spawn_loose(world, position, velocity, loose);
    }

    /// Throws a stack out of the front of the dispenser or dropper at `pos`, as vanilla does.
    pub(crate) fn throw_from_block(
        &mut self,
        world: &str,
        pos: Pos,
        facing: Side,
        stack: ItemStack,
    ) {
        let mut random = self.drop_random();
        let front = facing.from(pos);
        let toward = [0, 1, 2].map(|i| f64::from(front[i] - pos[i]));
        let mut position = [0, 1, 2].map(|i| f64::from(pos[i]) + 0.5 + 0.7 * toward[i]);
        position[1] -= if front[1] == pos[1] { 0.156_25 } else { 0.125 };
        let speed = unit(&mut random) * 0.1 + 0.2;
        let mode = [toward[0] * speed, 0.2, toward[2] * speed];
        let velocity = mode.map(|v| v + 0.103_365 * (unit(&mut random) - unit(&mut random)));
        let loose = Loose {
            content: Content::Item(stack),
            age: 0,
            delay: 0,
        };
        self.spawn_loose(world, position, velocity, loose);
    }

    /// Pops a stack out of the top of the jukebox at `pos`, as vanilla does.
    pub(crate) fn pop_above(&mut self, world: &str, [x, y, z]: Pos, stack: ItemStack) {
        let mut random = self.drop_random();
        let mut spread = |width: f64| (unit(&mut random) - 0.5) * width;
        let position = [
            f64::from(x) + 0.5 + spread(0.7),
            f64::from(y) + 1.01,
            f64::from(z) + 0.5 + spread(0.7),
        ];
        let velocity = [spread(0.2), 0.2, spread(0.2)];
        let loose = Loose {
            content: Content::Item(stack),
            age: 0,
            delay: BLOCK_DELAY,
        };
        self.spawn_loose(world, position, velocity, loose);
    }
}
