//! `moveBlocks`: the blocks turn into moving blocks, and the neighbours learn of it.

use std::collections::BTreeMap;

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::Prop;
use crate::vanilla::redstone::wire::sort_like_java;
use crate::vanilla::redstone::{Direction, Flags, Host, Kind, Moving, Redstone, offset};

impl Redstone {
    /// Moves what the piston at `piston` that faces `facing` moves. False if it cannot.
    pub(super) fn move_blocks<H: Host>(
        &self,
        h: &mut H,
        piston: BlockPos,
        facing: Direction,
        sticky: bool,
        extending: bool,
    ) -> bool {
        let arm = offset(piston, facing);
        if !extending && self.table.info(h.state(arm)).kind == Kind::PistonHead {
            h.set_state(arm, self.air, Flags::new(276));
        }
        let Some(structure) = self.resolve(h, piston, facing, extending) else {
            return false;
        };
        let way = if extending { facing } else { facing.opposite() };
        let moved: Vec<u32> = structure.push.iter().map(|&p| h.state(p)).collect();
        // Where blocks were and none comes.
        let mut left: BTreeMap<BlockPos, u32> = structure
            .push
            .iter()
            .copied()
            .zip(moved.iter().copied())
            .collect();
        let mut broken = Vec::new();
        for &pos in structure.destroy.iter().rev() {
            let state = h.state(pos);
            h.drop_resources(pos, state);
            h.set_state(pos, self.air, Flags::new(18));
            broken.push((pos, state));
        }
        let moving = self.moving_state(facing, false);
        let mut vacated = Vec::new();
        for (&from, &state) in structure.push.iter().zip(&moved).rev() {
            vacated.push((from, h.state(from)));
            let to = offset(from, way);
            left.remove(&to);
            h.set_state(to, moving, Flags::new(324));
            h.set_moving(to, Moving::new(state, facing.side(), extending, false));
        }
        if extending {
            let head = self.table.with_facing(self.head, facing);
            let head = self.table.with_sticky(head, sticky);
            let head = self.table.with_bool(head, Prop::Short, false);
            let moving = self.moving_state(facing, sticky);
            left.remove(&arm);
            h.set_state(arm, moving, Flags::new(324));
            h.set_moving(arm, Moving::new(head, facing.side(), true, true));
        }
        self.clear_left(h, &structure.push, &left);
        for &(pos, state) in &broken {
            self.removed(h, pos, state, false);
            self.indirect_shape_updates(h, pos, state);
            h.update_neighbors(pos, self.block_of(state));
        }
        for &(pos, state) in &vacated {
            h.update_neighbors(pos, self.block_of(state));
        }
        if extending {
            h.update_neighbors(arm, self.block_of(self.head));
        }
        true
    }

    /// Sets the places that blocks left to air, then updates the shapes around them.
    fn clear_left<H: Host>(&self, h: &mut H, pushed: &[BlockPos], left: &BTreeMap<BlockPos, u32>) {
        // Vanilla walks a `HashMap` of them.
        let mut order = pushed.to_vec();
        sort_like_java(&mut order);
        order.retain(|p| left.contains_key(p));
        for &pos in &order {
            h.set_state(pos, self.air, Flags::new(82));
        }
        for &pos in &order {
            if let Some(&old) = left.get(&pos) {
                self.indirect_shape_updates(h, pos, old);
                Self::update_shapes_around(h, pos);
                self.indirect_shape_updates(h, pos, self.air);
            }
        }
    }
}
