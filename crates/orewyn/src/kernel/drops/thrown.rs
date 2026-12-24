//! What dispensers and droppers throw out.

use orewyn_shared::world::behaviour::{Pos, Side};

use super::{Content, Loose, unit};
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

impl State {
    /// Throws a stack out of the front of the dispenser or dropper at `pos`, as vanilla's
    /// `DefaultDispenseItemBehavior` does.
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
}
