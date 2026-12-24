//! `DesertPyramidPiece` and `DesertPyramidStructure.afterPlace`.

mod basement;
mod cellar;
mod facade;
mod shell;

use std::rc::Rc;

use super::super::coded::{Frame, Painter};
use super::super::geom::Pos;
use super::super::piece::{AfterPlace, Site, StructurePiece};
use super::{Layout, Scattered};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::random::{
    LegacyPositionalFactory, LegacyRandom, PositionalFactory, RandomSource, shuffle,
};

/// The desert pyramid.
#[derive(Debug, Default)]
pub(in super::super) struct DesertPyramid;

impl Layout for DesertPyramid {
    const ID: &'static str = "minecraft:tedp";
    const SIZE: Pos = [21, 15, 21];
    const PLACED: &'static [&'static str] = &[
        "hasPlacedChest0",
        "hasPlacedChest1",
        "hasPlacedChest2",
        "hasPlacedChest3",
    ];

    fn settle(frame: &Frame, ctx: &mut Ctx<'_>, _: &Site) -> bool {
        // Drawn in every chunk, though only the first one's draw moves the piece.
        let offset = -ctx.random.next_int_bounded(3);
        frame.settle_on_lowest(ctx, offset);
        true
    }

    fn build(&self, p: &mut Painter<'_, '_>) {
        shell::pyramid(p);
        shell::towers(p);
        shell::halls(p);
        shell::corridors(p);
        facade::floor(p);
        facade::figures(p);
        basement::shaft(p);
        basement::chests(p);
        cellar::stairs(p);
        cellar::room(p);
    }
}

impl AfterPlace for Scattered<DesertPyramid> {
    fn after_place(
        &self,
        ctx: &mut Ctx<'_>,
        site: &Site,
        _: &[Rc<dyn StructurePiece>],
    ) -> Result<(), DataError> {
        let frame = &self.frame;
        let seed = ctx.region.seed;
        // The sand of the collapsed roof that always turns.
        let (corner, far) = cellar::ROOF;
        let mut random = positional(seed, frame.world(corner));
        let x = random.next_int_between_inclusive(corner[0], far[0]);
        let z = random.next_int_between_inclusive(corner[2], far[2]);
        suspicious(ctx, site, frame.world([x, corner[1], z]));

        let mut sand: Vec<Pos> = cellar::sand().map(|at| frame.world(at)).collect();
        // `Vec3i.compareTo`: by Y, then Z, then X.
        sand.sort_unstable_by_key(|&[x, y, z]| (y, z, x));
        sand.dedup();
        let bounds = frame.bbox();
        let centre = [0, 1, 2].map(|a| bounds.min[a] + (bounds.max[a] - bounds.min[a] + 1) / 2);
        let mut random = positional(seed, centre);
        shuffle(&mut sand, &mut random);
        let mut turn = random.next_int_between_inclusive(5, 7);
        for at in sand {
            if turn > 0 {
                turn -= 1;
                suspicious(ctx, site, at);
            } else if site.chunk_box.contains(at) {
                let plain = ctx.region.shared.registry.default_state("minecraft:sand");
                ctx.region
                    .set(at[0], at[1], at[2], plain.unwrap_or_default());
            }
        }
        Ok(())
    }
}

/// `RandomSource.createThreadLocalInstance(seed).forkPositional().at(at)`.
fn positional(seed: i64, [x, y, z]: Pos) -> LegacyRandom {
    let seed = LegacyRandom::new(seed).next_long();
    LegacyPositionalFactory::new(seed).at(x, y, z)
}

/// Suspicious sand with the pyramid's archaeology loot, seeded by its position.
fn suspicious(ctx: &mut Ctx<'_>, site: &Site, at @ [x, y, z]: Pos) {
    if !site.chunk_box.contains(at) {
        return;
    }
    let state = ctx
        .region
        .shared
        .registry
        .default_state("minecraft:suspicious_sand");
    ctx.region.set(x, y, z, state.unwrap_or_default());
    // `BlockPos.asLong`.
    let packed = (i64::from(x) & 0x03FF_FFFF) << 38
        | (i64::from(z) & 0x03FF_FFFF) << 12
        | (i64::from(y) & 0xFFF);
    ctx.region
        .set_loot(at, "minecraft:archaeology/desert_pyramid", packed);
}
