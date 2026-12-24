//! The trait through which pathfinding reads the world.

use orewyn_shared::world::BlockPos;

use super::PathType;

/// What pathfinding needs to know about one block state.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "these are independent properties of a block state"
)]
pub struct PathBlock {
    /// Vanilla's `getPathTypeFromState`: first the `#pathfinding_*` tags in
    /// [`PathType`] order, then lava, burning blocks, doors, fences and walls
    /// and closed fence gates, then `Blocked` if not land-pathfindable, then
    /// water, else `Open`.
    pub kind: PathType,
    /// The top of the collision shape above the block's origin; 0 if empty.
    pub top: f64,
    /// `BlockState.isAir`.
    pub air: bool,
    /// `isPathfindable(LAND)`: the collision shape is not a full block.
    pub land: bool,
    /// The fluid is in `#water`.
    pub water: bool,
    /// The fluid is empty.
    pub dry: bool,
    /// `BlockState.isSolid`.
    pub solid: bool,
}

impl PathBlock {
    /// Air.
    pub const AIR: Self = Self {
        kind: PathType::Open,
        top: 0.0,
        air: true,
        land: true,
        water: false,
        dry: true,
        solid: false,
    };
    /// A full solid block.
    pub const STONE: Self = Self::solid_of(PathType::Blocked, 1.0, false);
    /// A bottom slab: half a block high.
    pub const SLAB: Self = Self::solid_of(PathType::Open, 0.5, true);
    /// A fence or wall: one and a half blocks high.
    pub const FENCE: Self = Self::solid_of(PathType::Fence, 1.5, true);
    /// A closed wooden door.
    pub const WOOD_DOOR: Self = Self::solid_of(PathType::DoorWoodClosed, 1.0, true);
    /// A cactus or another damaging block.
    pub const CACTUS: Self = Self::solid_of(PathType::Damaging, 0.9375, true);
    /// Water.
    pub const WATER: Self = Self {
        kind: PathType::Water,
        water: true,
        dry: false,
        air: false,
        ..Self::AIR
    };
    /// Lava.
    pub const LAVA: Self = Self {
        kind: PathType::Lava,
        dry: false,
        air: false,
        ..Self::AIR
    };
    /// Fire.
    pub const FIRE: Self = Self {
        kind: PathType::Fire,
        air: false,
        ..Self::AIR
    };

    const fn solid_of(kind: PathType, top: f64, land: bool) -> Self {
        Self {
            kind,
            top,
            air: false,
            land,
            water: false,
            dry: true,
            solid: true,
        }
    }
}

/// A read-only view of a world, shared by the pool's workers. It must not
/// change while a batch runs.
pub trait PathWorld: Sync {
    /// The lowest block y of the world.
    fn min_y(&self) -> i32;

    /// The highest block y of the world.
    fn max_y(&self) -> i32;

    /// The block at `pos`; air outside the loaded world.
    fn block(&self, pos: BlockPos) -> PathBlock;

    /// Whether the box overlaps a collision shape. The default treats each
    /// shape as a full column up to [`PathBlock::top`].
    /// That is enough for [`crate::kernel::path::MapWorld`]; a world of real
    /// block states overrides it with `orewyn:physics/api`, as vanilla asks
    /// its collision shapes.
    fn collides(&self, min: [f64; 3], max: [f64; 3]) -> bool {
        let [x0, y0, z0] = min.map(super::ctx::floor);
        let [x1, y1, z1] = max.map(|v| super::ctx::floor(v - 1.0e-7));
        // One lower: a fence reaches half a block into the cell above it.
        (x0..=x1).any(|x| {
            (z0..=z1).any(|z| {
                (y0 - 1..=y1).any(|y| {
                    let top = self.block(BlockPos { x, y, z }).top;
                    let base = f64::from(y);
                    top > 0.0 && base < max[1] && base + top > min[1]
                })
            })
        })
    }
}
