//! The generation point of each structure type (`findGenerationPoint`), without its pieces
//! for the types that are not jigsaw.

use std::rc::Rc;

use super::context::{Context, Detail};
use super::corner::on_corner;
use super::data::StructureDef;
use super::fortress;
use super::geom::Pos;
use super::heights::Surface;
use super::jigsaw;
use super::json::full_id;
use super::mineshaft;
use super::ocean;
use super::piece::{AfterPlace, StructurePiece};
use super::placement::large_feature_random;
use super::stronghold;
use crate::worldgen::data::DataError;
use crate::worldgen::features::fossil_piece;
use crate::worldgen::features::jigsaw::JigsawStructurePiece;
use crate::worldgen::random::{LegacyRandom, RandomSource};
use crate::worldgen::terrain::Cell;

/// The sea level of the overworld.
const SEA_LEVEL: i32 = 63;

/// What a successful start is made of.
#[derive(Default)]
pub(super) struct Made {
    /// The pieces, for the types whose layout is ported.
    pub(super) pieces: Vec<Rc<dyn StructurePiece>>,
    /// The generation point of the types whose pieces are not built.
    #[cfg_attr(
        not(test),
        allow(dead_code, reason = "the piece builders of these types read it")
    )]
    pub(super) point: Option<Pos>,
    /// What the structure does after its pieces are placed.
    pub(super) after_place: Option<Rc<dyn AfterPlace>>,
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
            let waterlogging = def.json["liquid_settings"].as_str() != Some("ignore_waterlogging");
            return Ok(pieces.map(|pieces| Made {
                pieces: pieces
                    .into_iter()
                    .map(|piece| -> Rc<dyn StructurePiece> {
                        Rc::new(JigsawStructurePiece {
                            piece,
                            waterlogging,
                        })
                    })
                    .collect(),
                point: None,
                after_place: None,
            }));
        }
        "mineshaft" => {
            let mesa = def.json["mineshaft_type"].as_str() == Some("mesa");
            let made = mineshaft::layout(ctx, mesa, random, (cx, cz))?
                .filter(|(point, _)| ctx.biome_allows(*point))
                .map(|(_, pieces)| Made {
                    pieces,
                    point: None,
                    after_place: None,
                });
            return Ok(made);
        }
        "stronghold" => {
            let found = ctx.biome_allows(corner);
            return Ok(found.then(|| Made {
                pieces: if ctx.detail == Detail::Pieces {
                    stronghold::layout(ctx.terrain.seed(), (cx, cz))
                } else {
                    Vec::new()
                },
                point: Some(corner),
                after_place: None,
            }));
        }
        "swamp_hut" | "igloo" => on_top(ctx, (cx, cz), Surface::World),
        "buried_treasure" => {
            let top = on_top(ctx, (cx, cz), Surface::OceanFloor);
            let made = top.filter(|&p| ctx.biome_allows(p)).map(|_| Made {
                pieces: vec![super::buried_treasure::piece((cx, cz))],
                point: None,
                after_place: None,
            });
            return Ok(made);
        }
        "ocean_ruin" | "shipwreck" => return ocean::start(ctx, def, (cx, cz), &mut random),
        "desert_pyramid" => single_piece(ctx, (cx, cz), (21, 21)),
        "jungle_temple" => single_piece(ctx, (cx, cz), (12, 15)),
        "ocean_monument" => {
            let made = monument(ctx, (cx, cz))?.map(|_| Made {
                pieces: vec![super::monument::building(&mut random, (cx, cz))],
                point: None,
                after_place: None,
            });
            return Ok(made);
        }
        // An end city has the point of a mansion, in the End.
        "woodland_mansion" | "end_city" => return on_corner(ctx, def, (cx, cz), random),
        "fortress" => return Ok(fortress_start(ctx, random, (cx, cz))),
        "nether_fossil" => return fossil_start(ctx, &def.json, (cx, cz), random),
        "ruined_portal" => super::portal::point(ctx, def, (cx, cz), &mut random)?,
        _ => None,
    };
    Ok(point.filter(|&p| ctx.biome_allows(p)).map(|point| Made {
        point: Some(point),
        ..Made::default()
    }))
}

/// A fortress picks its height after it is built, so its generation point is at y 64.
fn fortress_start(ctx: &Context<'_>, random: LegacyRandom, (cx, cz): (i32, i32)) -> Option<Made> {
    let point = [cx * 16, 64, cz * 16];
    ctx.biome_allows(point).then(|| Made {
        pieces: fortress::layout(random, (cx, cz)),
        point: Some(point),
        after_place: None,
    })
}

/// The biome is checked at the point, before the rotation and the template are drawn.
fn fossil_start(
    ctx: &Context<'_>,
    json: &serde_json::Value,
    chunk: (i32, i32),
    mut random: LegacyRandom,
) -> Result<Option<Made>, DataError> {
    let Some(point) =
        nether_fossil(ctx, json, chunk, &mut random)?.filter(|&p| ctx.biome_allows(p))
    else {
        return Ok(None);
    };
    let size = |name: &str| ctx.library.template(name).map(|t| t.size);
    Ok(Some(Made {
        pieces: vec![fossil_piece::nether_fossil(&mut random, point, size)?],
        point: Some(point),
        after_place: None,
    }))
}

/// `onTopOfChunkCenter`, or `None` where no height of the column has a biome of the
/// structure, which saves the height.
pub(super) fn on_top(ctx: &Context<'_>, (cx, cz): (i32, i32), surface: Surface) -> Option<Pos> {
    let (x, z) = (cx * 16 + 8, cz * 16 + 8);
    if !ctx.may_allow_over_surface(x, z, -1) {
        return None;
    }
    let y = ctx.heights.first_free(ctx.terrain, x, z, surface) - 1;
    Some([x, y, z])
}

/// `getLowestY`: the lowest surface under the four corners of a box.
pub(super) fn lowest_y(ctx: &Context<'_>, x: i32, z: i32, (sx, sz): (i32, i32)) -> i32 {
    [(x, z), (x, z + sz), (x + sx, z), (x + sx, z + sz)]
        .map(|(px, pz)| ctx.heights.first_free(ctx.terrain, px, pz, Surface::World) - 1)
        .into_iter()
        .fold(i32::MAX, i32::min)
}

/// `SinglePieceStructure`: the temples need all corners at sea level or above.
fn single_piece(ctx: &Context<'_>, (cx, cz): (i32, i32), size: (i32, i32)) -> Option<Pos> {
    // The biome first: it is cheaper than the corners, and the answer is the same.
    let top = on_top(ctx, (cx, cz), Surface::World)?;
    (lowest_y(ctx, cx * 16, cz * 16, size) >= SEA_LEVEL).then_some(top)
}

fn monument(ctx: &Context<'_>, (cx, cz): (i32, i32)) -> Result<Option<Pos>, DataError> {
    if !ctx.may_allow_over_surface(cx * 16 + 8, cz * 16 + 8, -1) {
        return Ok(None);
    }
    let tag = full_id("required_ocean_monument_surrounding");
    let surrounding = ctx.library.biome_tag(&tag)?;
    let (x, z) = (cx * 16 + 9, cz * 16 + 9);
    let quarts = |v: i32| ((v - 29) >> 2)..=((v + 29) >> 2);
    let mut probe = ctx.terrain.biome_probe();
    for qz in quarts(z) {
        for qx in quarts(x) {
            if probe.any_in_column((qx, qz), quarts(SEA_LEVEL), |b| !surrounding.contains(b)) {
                return Ok(None);
            }
        }
    }
    let top = on_top(ctx, (cx, cz), Surface::OceanFloor);
    Ok(top.filter(|&p| ctx.biome_allows(p)))
}

/// The point of a nether fossil: down from a drawn height to the first air over solid
/// ground, above the lava sea.
fn nether_fossil(
    ctx: &Context<'_>,
    json: &serde_json::Value,
    (cx, cz): (i32, i32),
    random: &mut LegacyRandom,
) -> Result<Option<Pos>, DataError> {
    let x = cx * 16 + random.next_int_bounded(16);
    let z = cz * 16 + random.next_int_bounded(16);
    let sea = ctx.terrain.anchors().sea_level;
    let mut y = ctx.sample_height(&json["height"], random)?;
    // The biome first: it is far cheaper than the column.
    if !ctx.may_allow(x, z, (sea, y)) {
        return Ok(None);
    }
    let column = ctx.heights.column(ctx.terrain, x, z);
    let cell = |y: i32| {
        let index = usize::try_from(y - column.min_block_y).ok();
        solid_and_filled(index.and_then(|i| column.cells.get(i)))
    };
    while y > sea {
        y -= 1;
        if !cell(y + 1).1 && cell(y).0 {
            break;
        }
    }
    Ok((y > sea).then_some([x, y, z]))
}

/// Whether a base column cell is neither air nor a fluid, and whether it is not air.
pub(super) fn solid_and_filled(cell: Option<&Cell>) -> (bool, bool) {
    match cell {
        Some(Cell::Solid) => (true, true),
        Some(Cell::Block(b)) => (false, !b.is_air()),
        None => (false, false),
    }
}
