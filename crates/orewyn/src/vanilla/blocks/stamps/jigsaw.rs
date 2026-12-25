//! What a jigsaw block generates into the running world.
//!
//! Pools, processor lists and templates of the world's data packs win over the vanilla data.
//! `ponytail:` a column's free height is that of the world as it is and not of the noise, and
//! pieces keep no entities. Upgrade paths: the world's generator, and the entity codec.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView, JigsawBuild, JigsawStart};

use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::stamps::plot::{Plot, full_first};
use crate::vanilla::worldgen::data::{DataError, WorldgenData};
use crate::vanilla::worldgen::features::Library as Features;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::jigsaw::JigsawStructurePiece;
use crate::vanilla::worldgen::random::WorldgenRandom;
use crate::vanilla::worldgen::structure::{
    BBox, Ground, Library, Piece, Site, StructurePiece, Surface, from_block, large_feature_random,
};

/// The blocks around the pieces that the copy also holds, for what follows the ground.
const MARGIN: i32 = 16;

/// The running world, as the pieces grow in it.
struct Live<'a> {
    view: &'a dyn BlockView,
    library: Library,
    /// The height where the first jigsaw is.
    at: i32,
}

impl Ground for Live<'_> {
    fn library(&self) -> &Library {
        &self.library
    }

    fn first_free(&self, x: i32, z: i32, _: Surface) -> i32 {
        self.view.motion_surface(x, z).unwrap_or(self.at)
    }

    fn level(&self) -> (i32, i32) {
        // The world refuses the blocks outside its height when they are written.
        (i32::MIN / 2, i32::MAX / 2)
    }
}

/// The box around all the pieces, up and down as far as the ground goes under those that
/// follow it.
fn reach(world: World<'_>, pieces: &[Piece]) -> Option<BBox> {
    let mut all = pieces.iter().map(|p| p.bbox).reduce(BBox::union)?;
    for piece in pieces.iter().filter(|p| !p.element.rigid) {
        let BBox { min, max } = piece.bbox;
        let columns = (min[0]..=max[0]).flat_map(|x| (min[2]..=max[2]).map(move |z| (x, z)));
        for y in columns.filter_map(|(x, z)| world.view.motion_surface(x, z)) {
            all.min[1] = all.min[1].min(y);
            all.max[1] = all.max[1].max(y + max[1] - min[1]);
        }
    }
    Some(all)
}

/// The copy that holds all the pieces: only the chunks that one of them meets.
fn plot(world: World<'_>, lib: &Features, pieces: &[Piece], all: BBox) -> Plot {
    let mut chunks = BTreeSet::new();
    for BBox { min, max } in pieces.iter().map(|p| p.bbox) {
        let low = ChunkPos::of_block(min[0], min[2]);
        let high = ChunkPos::of_block(max[0], max[2]);
        chunks.extend((low.x..=high.x).flat_map(|x| (low.z..=high.z).map(move |z| (x, z))));
    }
    let centre = ChunkPos::of_block(all.min[0], all.min[2]);
    let chunks = chunks.into_iter().map(|(x, z)| ChunkPos { x, z });
    let bottom = all.min[1] - MARGIN;
    let height = all.max[1] + MARGIN - bottom + 1;
    Plot::copy(
        world,
        lib,
        (bottom, height),
        (centre, chunks),
        |_, state| state,
    )
}

fn build(
    world: World<'_>,
    lib: &Features,
    data: &Path,
    start: &JigsawStart<'_>,
) -> Result<JigsawBuild, DataError> {
    let root = data.join("data/minecraft");
    let library = match start.packs {
        Some(packs) => Library::new(root).with_packs(Arc::clone(packs)),
        None => Library::new(root),
    };
    // What the packs hold may change between two presses, so nothing of it is kept.
    let of_packs = start.packs.map(|packs| {
        let data = WorldgenData::new(data).with_packs(Arc::clone(packs));
        Features::new(Arc::clone(&lib.shared), data)
    });
    let lib = of_packs.as_ref().unwrap_or(lib);
    if library.pool(start.pool)?.is_none() {
        return Ok(JigsawBuild::default());
    }
    let live = Live {
        view: world.view,
        library,
        at: start.at[1],
    };
    let [x, _, z] = start.at;
    let random = large_feature_random(start.seed, x >> 4, z >> 4);
    let pool = (start.pool, start.target);
    let pieces: Vec<Piece> = from_block(&live, pool, start.levels, start.at, random)?;
    let Some(all) = reach(world, &pieces) else {
        return Ok(JigsawBuild::default());
    };
    let mut plot = plot(world, lib, &pieces, all);
    plot.region.write_anywhere();
    let site = Site {
        chunk: (x >> 4, z >> 4),
        chunk_box: BBox {
            min: [all.min[0], all.min[1] - MARGIN, all.min[2]],
            max: [all.max[0], all.max[1] + MARGIN, all.max[2]],
        },
        pivot: start.at,
    };
    let mut random = WorldgenRandom::new(start.seed);
    let mut ctx = Ctx {
        region: &mut plot.region,
        random: &mut random,
        lib,
    };
    for piece in pieces {
        let piece = JigsawStructurePiece {
            piece,
            waterlogging: true,
            keep_jigsaws: start.keep_jigsaws,
        };
        piece.post_process(&mut ctx, &site)?;
    }
    let (mut blocks, _) = plot.changes(world);
    full_first(world, &mut blocks);
    let loaded = plot
        .block_entities()
        .filter(|(pos, _)| world.view.state(*pos).is_some());
    Ok(JigsawBuild {
        block_entities: loaded.map(|(pos, data)| (pos, data.clone())).collect(),
        blocks,
    })
}

/// The blocks of the pieces, or `None` when the data cannot be read.
pub(super) fn generate(
    world: World<'_>,
    lib: &Features,
    data: &Path,
    start: &JigsawStart<'_>,
) -> Option<JigsawBuild> {
    build(world, lib, data, start)
        .inspect_err(|e| tracing::warn!("jigsaw pool `{}`: {e}", start.pool))
        .ok()
}
