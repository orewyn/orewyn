//! The pieces of a mineshaft as the piece interface sees them.

use std::collections::BTreeSet;
use std::rc::Rc;

use orewyn_shared::world::structures::SavedPiece;
use orewyn_shared::world::{Compound, Tag};

use super::{Kind, Shaft};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::structure::coded::Frame;
use crate::vanilla::worldgen::structure::geom::{BBox, Direction};
use crate::vanilla::worldgen::structure::piece::{Site, StructurePiece};

/// The blocks of a mineshaft that its pieces leave alone, by wood.
const OAK: [&str; 4] = [
    "minecraft:oak_planks",
    "minecraft:oak_log",
    "minecraft:oak_fence",
    "minecraft:iron_chain",
];
const DARK_OAK: [&str; 4] = [
    "minecraft:dark_oak_planks",
    "minecraft:dark_oak_log",
    "minecraft:dark_oak_fence",
    "minecraft:iron_chain",
];

/// `MineShaftPiece`.
#[derive(Debug)]
pub(super) struct Piece {
    pub(super) frame: Frame,
    pub(super) kind: Kind,
    /// Dark oak in the badlands, oak elsewhere.
    pub(super) mesa: bool,
    /// The biomes of `#mineshaft_blocking`.
    blocking: Rc<BTreeSet<String>>,
    /// The openings of the room's walls.
    pub(super) entrances: Rc<[BBox]>,
}

impl Piece {
    pub(super) fn new(
        shaft: Shaft,
        mesa: bool,
        blocking: Rc<BTreeSet<String>>,
        entrances: Rc<[BBox]>,
    ) -> Self {
        let orientation = match shaft.kind {
            Kind::Corridor { facing, .. } | Kind::Stairs(facing) => Some(facing),
            Kind::Room | Kind::Crossing { .. } => None,
        };
        let protected = if mesa { &DARK_OAK } else { &OAK };
        Self {
            frame: Frame::new(shaft.bbox, orientation, shaft.depth).keeping(protected),
            kind: shaft.kind,
            mesa,
            blocking,
            entrances,
        }
    }

    pub(super) fn planks(&self) -> &'static str {
        if self.mesa { DARK_OAK[0] } else { OAK[0] }
    }

    pub(super) fn log(&self) -> &'static str {
        if self.mesa { DARK_OAK[1] } else { OAK[1] }
    }

    pub(super) fn fence(&self) -> &'static str {
        if self.mesa { DARK_OAK[2] } else { OAK[2] }
    }

    /// How many five block sections a corridor has.
    pub(super) fn sections(&self) -> i32 {
        let b = self.frame.bbox();
        let along_z = matches!(
            self.frame.orientation,
            Some(Direction::North | Direction::South)
        );
        let axis = if along_z { 2 } else { 0 };
        (b.max[axis] - b.min[axis] + 1) / 5
    }

    /// `isInInvalidLocation`: a blocking biome in the middle of the part in this chunk, or a
    /// liquid on the faces of that part grown by one block.
    fn blocked(&self, ctx: &Ctx<'_>, site: &Site) -> bool {
        let grown = self.frame.bbox().inflated(1);
        let lo = [0, 1, 2].map(|a| grown.min[a].max(site.chunk_box.min[a]));
        let hi = [0, 1, 2].map(|a| grown.max[a].min(site.chunk_box.max[a]));
        let mid = [0, 1, 2].map(|a| i32::midpoint(lo[a], hi[a]));
        if self
            .blocking
            .contains(&*ctx.region.biome(mid[0], mid[1], mid[2]))
        {
            return true;
        }
        let liquid = |x: i32, y: i32, z: i32| {
            let name = ctx.region.shared.registry.name(ctx.region.get(x, y, z));
            matches!(name, "minecraft:water" | "minecraft:lava")
        };
        let (xs, ys, zs) = (lo[0]..=hi[0], lo[1]..=hi[1], lo[2]..=hi[2]);
        xs.clone().any(|x| {
            zs.clone()
                .any(|z| liquid(x, lo[1], z) || liquid(x, hi[1], z))
        }) || xs.into_iter().any(|x| {
            ys.clone()
                .any(|y| liquid(x, y, lo[2]) || liquid(x, y, hi[2]))
        }) || zs.into_iter().any(|z| {
            ys.clone()
                .any(|y| liquid(lo[0], y, z) || liquid(hi[0], y, z))
        })
    }

    /// The keys of `addAdditionalSaveData`.
    fn data(&self) -> (&'static str, Compound) {
        let flag = |on: bool| Tag::Byte(i8::from(on));
        let mut data = Compound::from([("MST".into(), Tag::Int(i32::from(self.mesa)))]);
        let mut put = |key: &str, value: Tag| data.insert(key.into(), value);
        let id = match self.kind {
            Kind::Room => {
                let boxes = self
                    .entrances
                    .iter()
                    .map(|b| Tag::IntArray(b.min.iter().chain(&b.max).copied().collect()));
                put("Entrances", Tag::List(boxes.collect()));
                "minecraft:msroom"
            }
            Kind::Corridor { rails, spiders, .. } => {
                put("hr", flag(rails));
                put("sc", flag(spiders));
                // Set once the spawner is placed; vanilla never looks at it again in a
                // chunk that is already decorated.
                put("hps", flag(false));
                put("Num", Tag::Int(self.sections()));
                "minecraft:mscorridor"
            }
            Kind::Crossing { facing, two_floors } => {
                put("tf", flag(two_floors));
                // `Direction.get2DDataValue`.
                let d = match facing {
                    Direction::West => 1,
                    Direction::North => 2,
                    Direction::East => 3,
                    _ => 0,
                };
                put("D", Tag::Byte(d));
                "minecraft:mscrossing"
            }
            Kind::Stairs(_) => "minecraft:msstairs",
        };
        (id, data)
    }
}

impl StructurePiece for Piece {
    fn bounding_box(&self) -> BBox {
        self.frame.bbox()
    }

    fn post_process(&self, ctx: &mut Ctx<'_>, site: &Site) -> Result<(), DataError> {
        if !self.blocked(ctx, site) {
            self.place_blocks(ctx, site);
        }
        Ok(())
    }

    fn save(&self) -> Option<SavedPiece> {
        let (id, data) = self.data();
        Some(SavedPiece::Coded(self.frame.saved(id, data)))
    }
}
