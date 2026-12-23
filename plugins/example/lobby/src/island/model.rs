//! The blocks of one chunk of the island. The builders draw the whole island and this keeps
//! what falls in the chunk, because a call has 20 ms before the host stops it. Later blocks
//! replace earlier ones, so a build can paint over itself.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn::satchel::geom::BlockPos;
use orewyn::satchel::shapes::{self, Fill};

/// Block states by position, as indices into a palette of state names.
pub struct Model {
    /// The kept columns: the chunk and one block around it, so that fences join across edges.
    x: [i32; 2],
    z: [i32; 2],
    blocks: BTreeMap<(i32, i32, i32), u16>,
    palette: Vec<String>,
    index: BTreeMap<String, u16>,
}

fn key(p: BlockPos) -> (i32, i32, i32) {
    (p.x, p.y, p.z)
}

impl Model {
    /// An empty model that keeps the blocks of the chunk at `cx`, `cz`.
    pub fn of_chunk(cx: i32, cz: i32) -> Self {
        Self {
            x: [cx * 16 - 1, cx * 16 + 16],
            z: [cz * 16 - 1, cz * 16 + 16],
            blocks: BTreeMap::new(),
            palette: Vec::new(),
            index: BTreeMap::new(),
        }
    }

    /// The part of `from..=to` that the model keeps, along x. Builders that fill large areas
    /// loop over this.
    pub fn xs(&self, from: i32, to: i32) -> core::ops::RangeInclusive<i32> {
        from.max(self.x[0])..=to.min(self.x[1])
    }

    /// Like [`Model::xs`], along z.
    pub fn zs(&self, from: i32, to: i32) -> core::ops::RangeInclusive<i32> {
        from.max(self.z[0])..=to.min(self.z[1])
    }

    /// Puts one block.
    pub fn put(&mut self, p: BlockPos, state: &str) {
        if !(self.x[0]..=self.x[1]).contains(&p.x) || !(self.z[0]..=self.z[1]).contains(&p.z) {
            return;
        }
        let id = match self.index.get(state) {
            Some(id) => *id,
            None => {
                let id = u16::try_from(self.palette.len()).unwrap_or(0);
                self.palette.push(state.to_string());
                self.index.insert(state.to_string(), id);
                id
            }
        };
        self.blocks.insert(key(p), id);
    }

    /// Puts one block where there is none yet.
    pub fn add(&mut self, p: BlockPos, state: &str) {
        if !self.blocks.contains_key(&key(p)) {
            self.put(p, state);
        }
    }

    /// The state name at a position.
    pub fn get(&self, p: BlockPos) -> Option<&str> {
        let id = self.blocks.get(&key(p))?;
        self.palette.get(usize::from(*id)).map(String::as_str)
    }

    /// Puts the positions of an `orewyn::satchel` shape, and passes on its error.
    pub fn shape<E: core::fmt::Display>(
        &mut self,
        positions: Result<Vec<BlockPos>, E>,
        state: &str,
    ) -> Result<(), String> {
        for p in positions.map_err(|e| e.to_string())? {
            self.put(p, state);
        }
        Ok(())
    }

    /// A solid box between two corners.
    pub fn fill(&mut self, a: [i32; 3], b: [i32; 3], state: &str) -> Result<(), String> {
        let (a, b) = (
            BlockPos::new(a[0], a[1], a[2]),
            BlockPos::new(b[0], b[1], b[2]),
        );
        self.shape(shapes::cuboid(a, b, Fill::Solid), state)
    }

    /// Every block, with its position.
    pub fn all(&self) -> impl Iterator<Item = (BlockPos, &str)> {
        self.blocks.iter().filter_map(|((x, y, z), id)| {
            let name = self.palette.get(usize::from(*id))?;
            Some((BlockPos::new(*x, *y, *z), name.as_str()))
        })
    }

    /// The blocks of the chunk itself, without the ring around it.
    pub fn chunk(&self) -> impl Iterator<Item = (BlockPos, &str)> {
        let [x0, x1] = self.x;
        let [z0, z1] = self.z;
        self.all()
            .filter(move |(p, _)| p.x > x0 && p.x < x1 && p.z > z0 && p.z < z1)
    }
}
