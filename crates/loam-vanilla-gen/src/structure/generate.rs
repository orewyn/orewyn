//! The generation point of each structure type (`findGenerationPoint`), without its pieces
//! for the types that are not jigsaw.

use super::context::Context;
use super::data::StructureDef;
use super::geom::{BBox, Pos, Rotation};
use super::heights::Surface;
use super::jigsaw;
use super::json::full_id;
use super::mineshaft;
use super::placement::large_feature_random;
use crate::data::DataError;
use crate::random::{LegacyRandom, RandomSource};
use crate::terrain::Cell;

/// The sea level of the overworld.
const SEA_LEVEL: i32 = 63;

/// What a successful start is made of.
#[derive(Default)]
pub(super) struct Made {
    /// Jigsaw pieces.
    pub(super) pieces: Vec<jigsaw::Piece>,
    /// The piece boxes of the other types whose layout is ported (mineshafts).
    pub(super) boxes: Vec<BBox>,
}

/// Tries to start `def` in chunk `(cx, cz)`.
pub(super) fn generate(
    ctx: &Context<'_>,
    def: &StructureDef,
    (cx, cz): (i32, i32),
) -> Result<Option<Made>, DataError> {
    let mut random = large_feature_random(ctx.terrain.seed(), cx, cz);
    let corner = [cx * 16, 0, cz * 16];
    let point = match def.kind.as_str() {
        "jigsaw" => {
            let pieces = jigsaw::start(ctx, &def.json, random, (cx, cz))?;
            return Ok(pieces.map(|pieces| Made {
                pieces,
                ..Made::default()
            }));
        }
        "mineshaft" => {
            let mesa = def.json["mineshaft_type"].as_str() == Some("mesa");
            let (point, boxes) = mineshaft::layout(ctx, mesa, random, (cx, cz))?;
            return Ok(ctx.biome_allows(point).then(|| Made {
                boxes,
                ..Made::default()
            }));
        }
        "stronghold" => Some(corner),
        "swamp_hut" | "igloo" => Some(on_top(ctx, (cx, cz), Surface::World)?),
        "buried_treasure" | "ocean_ruin" => Some(on_top(ctx, (cx, cz), Surface::OceanFloor)?),
        "shipwreck" => {
            let surface = if def.json["is_beached"].as_bool() == Some(true) {
                Surface::World
            } else {
                Surface::OceanFloor
            };
            Some(on_top(ctx, (cx, cz), surface)?)
        }
        "desert_pyramid" => single_piece(ctx, (cx, cz), (21, 21))?,
        "jungle_temple" => single_piece(ctx, (cx, cz), (12, 15))?,
        "ocean_monument" => monument(ctx, (cx, cz))?,
        "woodland_mansion" => mansion(ctx, (cx, cz), &mut random)?,
        "ruined_portal" => super::portal::point(ctx, def, (cx, cz), &mut random)?,
        // Nether and End structures: their terrain is not ported.
        _ => None,
    };
    Ok(point
        .filter(|&p| ctx.biome_allows(p))
        .map(|_| Made::default()))
}

/// `onTopOfChunkCenter`.
fn on_top(ctx: &Context<'_>, (cx, cz): (i32, i32), surface: Surface) -> Result<Pos, DataError> {
    let (x, z) = (cx * 16 + 8, cz * 16 + 8);
    let y = ctx.heights.first_free(ctx.terrain, x, z, surface)? - 1;
    Ok([x, y, z])
}

/// `getLowestY`: the lowest surface under the four corners of a box.
fn lowest_y(ctx: &Context<'_>, x: i32, z: i32, (sx, sz): (i32, i32)) -> Result<i32, DataError> {
    let mut lowest = i32::MAX;
    for (px, pz) in [(x, z), (x, z + sz), (x + sx, z), (x + sx, z + sz)] {
        let y = ctx
            .heights
            .first_free(ctx.terrain, px, pz, Surface::World)?;
        lowest = lowest.min(y - 1);
    }
    Ok(lowest)
}

/// `SinglePieceStructure`: the temples need all corners at sea level or above.
fn single_piece(
    ctx: &Context<'_>,
    (cx, cz): (i32, i32),
    size: (i32, i32),
) -> Result<Option<Pos>, DataError> {
    if lowest_y(ctx, cx * 16, cz * 16, size)? < SEA_LEVEL {
        return Ok(None);
    }
    on_top(ctx, (cx, cz), Surface::World).map(Some)
}

fn monument(ctx: &Context<'_>, (cx, cz): (i32, i32)) -> Result<Option<Pos>, DataError> {
    let surrounding = super::data::biome_tag(
        &ctx.library.root,
        &full_id("required_ocean_monument_surrounding"),
    )?;
    let (x, z) = (cx * 16 + 9, cz * 16 + 9);
    let quarts = |v: i32| ((v - 29) >> 2)..=((v + 29) >> 2);
    for qz in quarts(z) {
        for qx in quarts(x) {
            for qy in quarts(SEA_LEVEL) {
                if !surrounding.contains(&*ctx.terrain.biome_at_quart(qx, qy, qz)) {
                    return Ok(None);
                }
            }
        }
    }
    on_top(ctx, (cx, cz), Surface::OceanFloor).map(Some)
}

fn mansion(
    ctx: &Context<'_>,
    (cx, cz): (i32, i32),
    random: &mut LegacyRandom,
) -> Result<Option<Pos>, DataError> {
    let (x, z) = (cx * 16 + 7, cz * 16 + 7);
    let size = match Rotation::ALL[random.next_int_bounded(4) as usize] {
        Rotation::None => (5, 5),
        Rotation::Clockwise90 => (-5, 5),
        Rotation::Clockwise180 => (-5, -5),
        Rotation::Counterclockwise90 => (5, -5),
    };
    let y = lowest_y(ctx, x, z, size)?;
    Ok((y >= 60).then_some([x, y, z]))
}

/// Whether a base column cell is neither air nor a fluid, and whether it is not air.
pub(super) fn solid_and_filled(cell: Option<&Cell>) -> (bool, bool) {
    match cell {
        Some(Cell::Solid) => (true, true),
        Some(Cell::Block(b)) => (false, !b.is_air()),
        None => (false, false),
    }
}
