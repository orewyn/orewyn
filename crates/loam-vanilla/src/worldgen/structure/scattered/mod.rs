//! `ScatteredFeaturePiece`: the structures of one piece that code lays out on the ground, the
//! desert pyramid, the jungle temple and the swamp hut.
//!
//! ponytail: the mobs that vanilla spawns with a piece (the witch and the cat) are dropped, as
//! milestone 0.1.5 decides. Upgrade path: the entity framework of 0.3.0 adds a hook for them.

mod desert_pyramid;
mod jungle_temple;
mod swamp_hut;

use std::marker::PhantomData;
use std::rc::Rc;

use loam_world::structures::SavedPiece;
use loam_world::{Compound, Tag};

use super::coded::{Frame, Painter};
use super::generate::Made;
use super::geom::{BBox, Direction, Pos};
use super::piece::{Site, StructurePiece};
use crate::worldgen::data::DataError;
use crate::worldgen::features::ChunkData;
use crate::worldgen::features::feature::Ctx;
use crate::worldgen::random::RandomSource;

pub(super) use desert_pyramid::DesertPyramid;
pub(super) use jungle_temple::JungleTemple;
pub(super) use swamp_hut::SwampHut;

/// What one kind of scattered piece is.
pub(super) trait Layout: std::fmt::Debug + 'static {
    /// The piece type that a chunk saves.
    const ID: &'static str;
    /// Width, height and depth.
    const SIZE: Pos;
    /// The saved keys that say what the piece has placed.
    const PLACED: &'static [&'static str];

    /// Moves the piece to the ground; `false` while it cannot.
    fn settle(frame: &Frame, ctx: &mut Ctx<'_>, site: &Site) -> bool {
        frame.settle_on_average(ctx, site, 0)
    }

    /// Writes the blocks.
    fn build(&self, painter: &mut Painter<'_, '_>);
}

/// A piece of the kind `L`.
#[derive(Debug)]
pub(super) struct Scattered<L> {
    frame: Frame,
    layout: PhantomData<L>,
}

impl<L: Layout + Default> Scattered<L> {
    /// The piece that starts in chunk `(cx, cz)`, facing a direction drawn from `random`.
    fn new(random: &mut impl RandomSource, (cx, cz): (i32, i32)) -> Self {
        // `Direction.Plane.HORIZONTAL.getRandomDirection`.
        const HORIZONTAL: [Direction; 4] = [
            Direction::North,
            Direction::East,
            Direction::South,
            Direction::West,
        ];
        let facing = HORIZONTAL[random.next_int_bounded(4) as usize % 4];
        let bbox = Frame::oriented_box([cx * 16, 64, cz * 16], facing, L::SIZE);
        Self {
            frame: Frame::new(bbox, Some(facing), 0),
            layout: PhantomData,
        }
    }
}

impl<L: Layout + Default> StructurePiece for Scattered<L> {
    fn bounding_box(&self) -> BBox {
        self.frame.bbox()
    }

    fn post_process(&self, ctx: &mut Ctx<'_>, site: &Site) -> Result<(), DataError> {
        if L::settle(&self.frame, ctx, site) {
            let frame = &self.frame;
            L::default().build(&mut Painter { frame, ctx, site });
        }
        Ok(())
    }

    fn restore(&self, chunk: Option<&ChunkData>) {
        self.frame.restore(chunk);
    }

    fn save(&self) -> Option<SavedPiece> {
        let [width, height, depth] = L::SIZE;
        let ground = self.frame.height();
        let mut data: Compound = [
            ("Width", width),
            ("Height", height),
            ("Depth", depth),
            ("HPos", ground.unwrap_or(-1)),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), Tag::Int(value)))
        .collect();
        // ponytail: a piece that settled counts as having placed everything. Only vanilla reads
        // these, and only to place again, which it does not in a chunk that is generated.
        for key in L::PLACED {
            data.insert((*key).to_owned(), Tag::Byte(i8::from(ground.is_some())));
        }
        Some(SavedPiece::Coded(self.frame.saved(L::ID, data)))
    }
}

/// The start of a swamp hut in `chunk`.
pub(super) fn swamp_hut(random: &mut impl RandomSource, chunk: (i32, i32)) -> Made {
    Made::of(Rc::new(Scattered::<SwampHut>::new(random, chunk)))
}

/// The start of a jungle temple in `chunk`.
pub(super) fn jungle_temple(random: &mut impl RandomSource, chunk: (i32, i32)) -> Made {
    Made::of(Rc::new(Scattered::<JungleTemple>::new(random, chunk)))
}

/// The start of a desert pyramid in `chunk`.
pub(super) fn desert_pyramid(random: &mut impl RandomSource, chunk: (i32, i32)) -> Made {
    let piece = Rc::new(Scattered::<DesertPyramid>::new(random, chunk));
    let after: Rc<Scattered<DesertPyramid>> = Rc::clone(&piece);
    Made {
        after_place: Some(after),
        ..Made::of(piece)
    }
}
