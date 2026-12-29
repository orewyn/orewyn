//! What every evaluator shares during one search: the world, the mob, the
//! caches and the record of which blocks were read.

use orewyn_shared::world::BlockPos;

use super::scratch::Scratch;
use super::table::pack;
use super::{Mode, Mover, PathBlock, PathType, PathWorld};

/// The block column or row that holds `v`.
#[allow(
    clippy::cast_possible_truncation,
    reason = "saturates far outside any world"
)]
pub(super) fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// A block position from coordinates.
pub(super) fn containing(x: f64, y: f64, z: f64) -> BlockPos {
    BlockPos {
        x: floor(x),
        y: floor(y),
        z: floor(z),
    }
}

/// `pos` moved by the offsets.
pub(super) const fn offset(pos: BlockPos, x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos {
        x: pos.x + x,
        y: pos.y + y,
        z: pos.z + z,
    }
}

pub(super) struct Ctx<'a, W: ?Sized> {
    pub world: &'a W,
    pub mover: &'a Mover,
    pub s: &'a mut Scratch,
    /// The mob's size in whole blocks: width and height.
    pub size: (i32, i32),
}

impl<'a, W: PathWorld + ?Sized> Ctx<'a, W> {
    pub(super) fn new(world: &'a W, mover: &'a Mover, s: &'a mut Scratch) -> Self {
        s.clear();
        let cells = |v: f32| floor(f64::from(v + 1.0));
        Self {
            world,
            mover,
            s,
            size: (cells(mover.width), cells(mover.height)),
        }
    }

    pub(super) fn block(&mut self, pos: BlockPos) -> PathBlock {
        self.s.read(pos);
        self.world.block(pos)
    }

    pub(super) fn malus(&self, kind: PathType) -> f32 {
        self.mover.malus.get(kind)
    }

    pub(super) fn mob_pos(&self) -> BlockPos {
        let [x, y, z] = self.mover.pos;
        containing(x, y, z)
    }

    /// Whether the mob walks on lava and its feet are in it.
    pub(super) fn in_lava_it_walks(&mut self) -> bool {
        self.mover.can_walk_on_lava && self.block(self.mob_pos()).kind == PathType::Lava
    }

    /// The mob's bounding box.
    pub(super) fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        let [x, y, z] = self.mover.pos;
        let half = f64::from(self.mover.width) / 2.0;
        let top = y + f64::from(self.mover.height);
        ([x - half, y, z - half], [x + half, top, z + half])
    }

    pub(super) fn collides(&mut self, min: [f64; 3], max: [f64; 3]) -> bool {
        self.s.read(containing(min[0], min[1] - 1.0, min[2]));
        self.s.read(containing(max[0], max[1], max[2]));
        self.world.collides(min, max)
    }

    /// The path type of the mob standing at `pos`, cached for the search.
    pub(super) fn kind_at(&mut self, pos: BlockPos) -> PathType {
        let key = pack(pos);
        if let Some(i) = self.s.kinds.get(key) {
            return PathType::ALL[i as usize];
        }
        let kind = self.kind_of_mob(pos);
        self.s.kinds.insert(key, kind as u32);
        kind
    }

    /// Whether this search walks: `Walk` and `Climb` share one evaluator.
    pub(super) fn walks(&self) -> bool {
        matches!(self.mover.mode, Mode::Walk | Mode::Climb)
    }
}
