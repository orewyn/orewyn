//! Pistons and sticky pistons (`PistonBaseBlock`): when they move, and what a block event does.

mod head;
mod moving;
mod push;
mod resolve;

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::signal::Wires;
use crate::vanilla::redstone::state::Prop;
use crate::vanilla::redstone::{
    BlockId, Direction, Flags, Host, Kind, Moving, PushReaction, Redstone, offset,
};

/// The block events of a piston.
const EXTEND: u8 = 0;
const CONTRACT: u8 = 1;
/// Contract, and leave behind the block that still moves.
const DROP: u8 = 2;

impl Redstone {
    /// `getNeighborSignal`: any side but the face, the block itself from below, and, which is
    /// quasi-connectivity, any side of the block above but its bottom.
    fn piston_signal<H: Host>(&self, h: &H, pos: BlockPos, facing: Direction) -> bool {
        let gives = |at, dir| self.signal(h, at, dir, Wires::Signal) > 0;
        let beside = |from: BlockPos, but: Direction| {
            Direction::ALL
                .into_iter()
                .any(|d| d != but && gives(offset(from, d), d))
        };
        beside(pos, facing)
            || gives(pos, Direction::Down)
            || beside(offset(pos, Direction::Up), Direction::Down)
    }

    /// `checkIfExtend`: queues a block event where the signal and the arm differ.
    pub(crate) fn check_piston<H: Host>(&self, h: &mut H, pos: BlockPos) {
        let i = self.table.info(h.state(pos));
        let extend = self.piston_signal(h, pos, i.facing);
        let event = if extend && !i.extended {
            if self.resolve(h, pos, i.facing, true).is_none() {
                return;
            }
            EXTEND
        } else if !extend && i.extended {
            if self.still_extending(h, pos, i.facing) {
                DROP
            } else {
                CONTRACT
            }
        } else {
            return;
        };
        h.block_event(pos, i.block, event, i.facing as u8);
    }

    /// Whether the block two ahead is one that this piston pushed this very moment.
    fn still_extending<H: Host>(&self, h: &H, pos: BlockPos, facing: Direction) -> bool {
        let two = offset(offset(pos, facing), facing);
        let i = self.table.info(h.state(two));
        i.kind == Kind::MovingPiston
            && i.facing == facing
            && h.moving(two).is_some_and(|m| {
                m.extending && (m.previous < 0.5 || h.game_time() == m.ticked || h.in_tick())
            })
    }

    /// The farthest place along its facing that the block event `id` of the piston at `pos`
    /// fills or takes a block from; `None` for a block that is no piston.
    pub fn piston_reach<H: Host>(&self, h: &H, at: [i32; 3], id: u8) -> Option<[i32; 3]> {
        let [x, y, z] = at;
        let pos = BlockPos { x, y, z };
        let info = self.table.info(h.state(pos));
        let Kind::Piston { sticky } = info.kind else {
            return None;
        };
        let (facing, extending) = (info.facing, id == EXTEND);
        let mut reach = offset(pos, facing);
        let moves = (extending || (sticky && id == CONTRACT))
            .then(|| self.resolve(h, pos, facing, extending))
            .flatten();
        let Some(moves) = moves else {
            return Some([reach.x, reach.y, reach.z]);
        };
        let pushed = moves
            .push
            .iter()
            .map(|&p| if extending { offset(p, facing) } else { p });
        let [dx, dy, dz] = facing.side().from([0, 0, 0]);
        let along = |p: BlockPos| p.x * dx + p.y * dy + p.z * dz;
        for p in pushed.chain(moves.destroy.iter().copied()) {
            if along(p) > along(reach) {
                reach = p;
            }
        }
        Some([reach.x, reach.y, reach.z])
    }

    /// `triggerEvent`: a queued block event of the block at `pos`, which `block` queued. True
    /// if the clients are to play it too.
    pub fn block_event<H: Host>(
        &self,
        h: &mut H,
        pos: BlockPos,
        block: BlockId,
        id: u8,
        param: u8,
    ) -> bool {
        let state = h.state(pos);
        let i = self.table.info(state);
        if i.block != block {
            return false;
        }
        let Kind::Piston { sticky } = i.kind else {
            return self.signal_event(h, pos, id);
        };
        let extended = self.table.with_bool(state, Prop::Extended, true);
        let powered = self.piston_signal(h, pos, i.facing);
        if powered && id != EXTEND {
            h.set_state(pos, extended, Flags::SHAPES);
            return false;
        }
        if id == EXTEND {
            if !powered || !self.move_blocks(h, pos, i.facing, sticky, true) {
                return false;
            }
            h.set_state(pos, extended, Flags::new(67));
            h.piston_sound(pos, true);
        } else {
            let facing = Direction::ALL.get(usize::from(param & 7)).copied();
            self.contract(h, pos, facing.unwrap_or(i.facing), id, sticky);
            h.piston_sound(pos, false);
        }
        true
    }

    /// The contraction: the piston turns into a moving block, and a sticky one pulls.
    fn contract<H: Host>(&self, h: &mut H, pos: BlockPos, to: Direction, id: u8, sticky: bool) {
        let state = h.state(pos);
        let i = self.table.info(state);
        let facing = i.facing;
        let arm = offset(pos, facing);
        self.final_tick(h, arm);
        let base = self.table.with_bool(state, Prop::Extended, false);
        let base = self.table.with_facing(base, to);
        let moving = self.moving_state(facing, sticky);
        h.set_state(pos, moving, Flags::new(276));
        h.set_moving(pos, Moving::new(base, facing.side(), false, true));
        h.update_neighbors(pos, self.table.info(moving).block);
        Self::update_shapes_around(h, pos);
        if !sticky {
            self.remove_block(h, arm);
            return;
        }
        let two = offset(arm, facing);
        let pulled = h.state(two);
        let p = self.table.info(pulled);
        let own = p.kind == Kind::MovingPiston
            && h.moving(two)
                .is_some_and(|m| m.facing == facing.side() && m.extending);
        if own {
            self.final_tick(h, two);
            return;
        }
        let back = facing.opposite();
        let pulls = id == CONTRACT
            && pulled != self.air
            && self.is_pushable(h, pulled, two, back, false, facing)
            && (h.pushing(pulled).reaction == PushReaction::PushPull
                || matches!(p.kind, Kind::Piston { .. }));
        if pulls {
            self.move_blocks(h, pos, facing, sticky, false);
        } else {
            self.remove_block(h, arm);
        }
    }

    /// `removeBlock`.
    // ponytail: leaves air, not the water of a waterlogged block. Upgrade path: the fluid
    // state of a state in [`Host`].
    fn remove_block<H: Host>(&self, h: &mut H, pos: BlockPos) {
        h.set_state(pos, self.air, Flags::ALL);
    }

    /// The moving piston state of a direction and type.
    fn moving_state(&self, facing: Direction, sticky: bool) -> u32 {
        let state = self.table.with_facing(self.moving, facing);
        self.table.with_sticky(state, sticky)
    }

    /// `updateNeighbourShapes`.
    fn update_shapes_around<H: Host>(h: &mut H, pos: BlockPos) {
        for dir in Direction::SHAPE_ORDER {
            h.shape_update(offset(pos, dir), dir.opposite(), pos);
        }
    }
}
