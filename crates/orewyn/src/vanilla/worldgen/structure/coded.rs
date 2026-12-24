//! What the coded pieces share: the base of `StructurePiece` with its local coordinates and
//! block writers.

mod boxes;
mod brush;
mod chest;
mod ground;
mod paint;

use std::cell::Cell;

use orewyn_shared::world::Compound;
use orewyn_shared::world::structures::CodedPiece;

pub use boxes::{BlockSelector, BoxSpec};
pub use brush::Brush;
pub use chest::reorient;
pub use paint::Painter;

use super::geom::{BBox, Direction, Mirror, Pos, Rotation};
use super::piece::Site;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::{State, flag};

/// The blocks that vanilla marks for post processing when a piece places them.
const SHAPE_CHECK_BLOCKS: [&str; 12] = [
    "minecraft:nether_brick_fence",
    "minecraft:torch",
    "minecraft:wall_torch",
    "minecraft:oak_fence",
    "minecraft:spruce_fence",
    "minecraft:dark_oak_fence",
    "minecraft:pale_oak_fence",
    "minecraft:acacia_fence",
    "minecraft:birch_fence",
    "minecraft:jungle_fence",
    "minecraft:ladder",
    "minecraft:iron_bars",
];

/// The box and orientation of a coded piece, which its local coordinates are relative to.
///
/// Every writer takes local coordinates, clips to [`Site::chunk_box`], and turns the block
/// state with the piece.
#[derive(Debug)]
pub struct Frame {
    bbox: Cell<BBox>,
    /// The lowest Y of the box as it was made.
    floor: i32,
    /// The ground height that the box was moved to.
    height: Cell<Option<i32>>,
    /// The direction the piece faces; `None` takes local coordinates as world ones.
    pub orientation: Option<Direction>,
    /// `genDepth`.
    pub depth: i32,
    /// The blocks that no writer of the piece replaces (`canBeReplaced`).
    protected: &'static [&'static str],
}

impl Frame {
    /// A frame of `bbox` facing `orientation`.
    #[must_use]
    pub fn new(bbox: BBox, orientation: Option<Direction>, depth: i32) -> Self {
        Self {
            bbox: Cell::new(bbox),
            floor: bbox.min[1],
            height: Cell::new(None),
            orientation,
            depth,
            protected: &[],
        }
    }

    /// The same frame, which leaves the `protected` blocks as they are.
    #[must_use]
    pub fn keeping(mut self, protected: &'static [&'static str]) -> Self {
        self.protected = protected;
        self
    }

    /// `makeBoundingBox`: the box of `size` with its low corner at `corner`, its width and
    /// depth swapped where the piece faces west or east.
    #[must_use]
    pub fn oriented_box(corner: Pos, facing: Direction, [width, height, depth]: Pos) -> BBox {
        let along_z = matches!(facing, Direction::North | Direction::South);
        let (x, z) = if along_z {
            (width, depth)
        } else {
            (depth, width)
        };
        BBox {
            min: corner,
            max: [corner[0] + x - 1, corner[1] + height - 1, corner[2] + z - 1],
        }
    }

    /// The box.
    #[must_use]
    pub fn bbox(&self) -> BBox {
        self.bbox.get()
    }

    /// Moves the box.
    pub fn move_by(&self, by: Pos) {
        self.bbox.set(self.bbox.get().moved(by));
    }

    /// The mirror and rotation that `setOrientation` gives the blocks of a piece.
    #[must_use]
    pub fn turn(&self) -> (Mirror, Rotation) {
        match self.orientation {
            Some(Direction::South) => (Mirror::LeftRight, Rotation::None),
            Some(Direction::West) => (Mirror::LeftRight, Rotation::Clockwise90),
            Some(Direction::East) => (Mirror::None, Rotation::Clockwise90),
            _ => (Mirror::None, Rotation::None),
        }
    }

    /// `getWorldPos`.
    #[must_use]
    pub fn world(&self, [x, y, z]: Pos) -> Pos {
        let b = self.bbox.get();
        let Some(facing) = self.orientation else {
            return [x, y, z];
        };
        let y = y + b.min[1];
        match facing {
            Direction::North => [b.min[0] + x, y, b.max[2] - z],
            Direction::South => [b.min[0] + x, y, b.min[2] + z],
            Direction::West => [b.max[0] - z, y, b.min[2] + x],
            Direction::East => [b.min[0] + z, y, b.min[2] + x],
            Direction::Down | Direction::Up => [x, y, z],
        }
    }

    /// `placeBlock`.
    pub fn place(&self, ctx: &mut Ctx<'_>, site: &Site, state: State, local: Pos) {
        let at = self.world(local);
        if !site.chunk_box.contains(at) {
            return;
        }
        let old = ctx.region.get(at[0], at[1], at[2]);
        if self
            .protected
            .contains(&ctx.region.shared.registry.name(old))
        {
            return;
        }
        let (mirror, rotation) = self.turn();
        let shared = &ctx.region.shared;
        let state = shared
            .registry
            .rotate(shared.registry.mirror(state, mirror), rotation);
        let marks = SHAPE_CHECK_BLOCKS.contains(&shared.registry.name(state));
        ctx.region.set(at[0], at[1], at[2], state);
        if marks {
            ctx.region.mark(at[0], at[1], at[2]);
        }
    }

    /// `getBlock`: the state there, or `None` (vanilla's air) outside the chunk box.
    #[must_use]
    pub fn get(&self, ctx: &Ctx<'_>, site: &Site, local: Pos) -> Option<State> {
        let at = self.world(local);
        site.chunk_box
            .contains(at)
            .then(|| ctx.region.get(at[0], at[1], at[2]))
    }

    /// Whether the block there is air, as `getBlock(..).isAir()` answers.
    #[must_use]
    pub fn is_air(&self, ctx: &Ctx<'_>, site: &Site, local: Pos) -> bool {
        self.get(ctx, site, local)
            .is_none_or(|s| ctx.region.shared.registry.has(s, flag::AIR))
    }

    /// The saved form, with the keys of the piece type in `data`.
    #[must_use]
    pub fn saved(&self, id: &'static str, data: Compound) -> CodedPiece {
        let ([x0, y0, z0], [x1, y1, z1]) = (self.bbox().min, self.bbox().max);
        CodedPiece {
            id,
            bounding_box: [x0, y0, z0, x1, y1, z1],
            // `Direction.get2DDataValue`.
            orientation: match self.orientation {
                Some(Direction::South) => 0,
                Some(Direction::West) => 1,
                Some(Direction::North) => 2,
                Some(Direction::East) => 3,
                _ => -1,
            },
            depth: self.depth,
            data,
        }
    }
}

#[cfg(test)]
mod tests;
