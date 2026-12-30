//! Which blocks a piston moves and breaks (`PistonStructureResolver`).

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::{Direction, Host, Kind, PushReaction, Redstone, offset};

/// The most blocks that a piston moves.
const LIMIT: usize = 12;

/// What a piston would move.
#[derive(Debug, Default)]
pub(super) struct Structure {
    /// The blocks to move, in vanilla's order.
    pub push: Vec<BlockPos>,
    /// The blocks to break.
    pub destroy: Vec<BlockPos>,
}

/// One run of the resolver.
struct Resolver<'a, H> {
    engine: &'a Redstone,
    h: &'a H,
    piston: BlockPos,
    /// The way the blocks move.
    push: Direction,
    out: Structure,
}

impl Redstone {
    /// Whether a piston moves `state` at `pos` in `direction`.
    pub(super) fn is_pushable<H: Host>(
        &self,
        h: &H,
        state: u32,
        pos: BlockPos,
        direction: Direction,
        allow_destroy: bool,
        connection: Direction,
    ) -> bool {
        let (lowest, highest) = h.height();
        // A block that is pushed into a chunk that is not there would be lost.
        let inside = pos.y >= lowest && pos.y <= highest && h.within_border(pos);
        if !inside || !h.loaded(pos) {
            return false;
        }
        if state == self.air {
            return true;
        }
        if (direction == Direction::Down && pos.y == lowest)
            || (direction == Direction::Up && pos.y == highest)
        {
            return false;
        }
        let i = self.table.info(state);
        let facts = h.pushing(state);
        if matches!(i.kind, Kind::Piston { .. }) {
            if i.extended {
                return false;
            }
        } else {
            if facts.fixed {
                return false;
            }
            match facts.reaction {
                PushReaction::Immovable => return false,
                PushReaction::Popped => return allow_destroy,
                PushReaction::Push => return direction == connection,
                PushReaction::PushPull => {}
            }
        }
        !facts.block_entity
    }

    /// What the piston at `piston` that faces `facing` would move, or `None` if it cannot.
    pub(super) fn resolve<H: Host>(
        &self,
        h: &H,
        piston: BlockPos,
        facing: Direction,
        extending: bool,
    ) -> Option<Structure> {
        let ahead = offset(piston, facing);
        let (push, start) = if extending {
            (facing, ahead)
        } else {
            (facing.opposite(), offset(ahead, facing))
        };
        let mut r = Resolver {
            engine: self,
            h,
            piston,
            push,
            out: Structure::default(),
        };
        let state = h.state(start);
        if !self.is_pushable(h, state, start, push, false, facing) {
            let popped = extending && h.pushing(state).reaction == PushReaction::Popped;
            r.out.destroy.push(start);
            return popped.then_some(r.out);
        }
        if !r.line(start, push) {
            return None;
        }
        let mut at = 0;
        while let Some(&pos) = r.out.push.get(at) {
            if r.sticky(h.state(pos)) && !r.branches(pos) {
                return None;
            }
            at += 1;
        }
        Some(r.out)
    }
}

impl<H: Host> Resolver<'_, H> {
    fn kind(&self, state: u32) -> Kind {
        self.engine.table.info(state).kind
    }

    fn sticky(&self, state: u32) -> bool {
        matches!(self.kind(state), Kind::Slime | Kind::Honey)
    }

    fn stick(&self, a: u32, b: u32) -> bool {
        match (self.kind(a), self.kind(b)) {
            (Kind::Honey, Kind::Slime) | (Kind::Slime, Kind::Honey) => false,
            _ => self.sticky(a) || self.sticky(b),
        }
    }

    fn pushable(&self, pos: BlockPos, allow_destroy: bool, connection: Direction) -> bool {
        let state = self.h.state(pos);
        self.engine
            .is_pushable(self.h, state, pos, self.push, allow_destroy, connection)
    }

    /// The line through `start`, with what sticks behind it and what it pushes ahead. False if the
    /// piston cannot move.
    fn line(&mut self, start: BlockPos, connection: Direction) -> bool {
        let state = self.h.state(start);
        if state == self.engine.air
            || !self.pushable(start, false, connection)
            || start == self.piston
            || self.out.push.contains(&start)
        {
            return true;
        }
        let Some(line) = self.behind(start, state) else {
            return false;
        };
        let added = line.len();
        self.out.push.extend(line.into_iter().rev());
        self.ahead(start, added)
    }

    /// `start`, whose block is `state`, and what sticks behind it, or `None` if that makes too
    /// many blocks.
    fn behind(&self, start: BlockPos, mut state: u32) -> Option<Vec<BlockPos>> {
        let back = self.push.opposite();
        let mut line = vec![start];
        let mut behind = start;
        while self.sticky(state) {
            behind = offset(behind, back);
            let next = self.h.state(behind);
            if next == self.engine.air
                || !self.stick(state, next)
                || !self.pushable(behind, false, back)
                || behind == self.piston
            {
                break;
            }
            state = next;
            line.push(behind);
            if line.len() + self.out.push.len() > LIMIT {
                return None;
            }
        }
        (line.len() + self.out.push.len() <= LIMIT).then_some(line)
    }

    /// Goes on from `start`, the front of the last line of `added` blocks, to what that line
    /// pushes. False if the piston cannot move.
    fn ahead(&mut self, start: BlockPos, mut added: usize) -> bool {
        let mut at = start;
        loop {
            at = offset(at, self.push);
            if let Some(hit) = self.out.push.iter().position(|&p| p == at) {
                return self.collide(added, hit);
            }
            // The head of a piston that pulls is gone before anything moves.
            let head = self.kind(self.h.state(at)) == Kind::PistonHead
                && at == offset(self.piston, self.push.opposite());
            if head || self.h.state(at) == self.engine.air && self.h.loaded(at) {
                return true;
            }
            if !self.pushable(at, true, self.push) || at == self.piston {
                return false;
            }
            if self.h.pushing(self.h.state(at)).reaction == PushReaction::Popped {
                self.out.destroy.push(at);
                return true;
            }
            if self.out.push.len() >= LIMIT {
                return false;
            }
            self.out.push.push(at);
            added += 1;
        }
    }

    /// The last line, of `added` blocks, ran into the block at `hit`: it moves in front of
    /// that block, and the branches up to there are looked at again.
    fn collide(&mut self, added: usize, hit: usize) -> bool {
        let split = self.out.push.len() - added;
        if let Some(rest) = self.out.push.get_mut(hit..) {
            rest.rotate_left(split - hit);
        }
        let mut at = 0;
        while at <= hit + added {
            let Some(&pos) = self.out.push.get(at) else {
                break;
            };
            if self.sticky(self.h.state(pos)) && !self.branches(pos) {
                return false;
            }
            at += 1;
        }
        true
    }

    /// The lines beside a slime or honey block.
    fn branches(&mut self, from: BlockPos) -> bool {
        let state = self.h.state(from);
        let push = self.push;
        Direction::ALL
            .into_iter()
            .filter(|d| !d.same_axis(push))
            .all(|dir| {
                let beside = offset(from, dir);
                !self.stick(self.h.state(beside), state) || self.line(beside, dir)
            })
    }
}
