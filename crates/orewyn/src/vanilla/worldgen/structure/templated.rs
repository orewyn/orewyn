//! The starts of the structures whose pieces are templates that code places: igloos, ruined
//! portals and nether fossils.

use super::context::Context;
use super::data::StructureDef;
use super::generate::{Made, nether_fossil};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::fossil_piece;
use crate::vanilla::worldgen::features::template_piece::{
    igloo as pieces, ruined_portal as portal_piece,
};
use crate::vanilla::worldgen::random::LegacyRandom;

/// The start of an igloo in `chunk`.
pub(super) fn igloo(
    ctx: &Context<'_>,
    random: &mut LegacyRandom,
    chunk: (i32, i32),
) -> Result<Made, DataError> {
    let size = |name: &str| Ok(ctx.library.template(name)?.size);
    Ok(Made {
        pieces: pieces::pieces(random, chunk, size)?,
        ..Made::default()
    })
}

/// The start of a ruined portal in `chunk`, if it can be there.
pub(super) fn ruined_portal(
    ctx: &Context<'_>,
    def: &StructureDef,
    chunk: (i32, i32),
    random: &mut LegacyRandom,
) -> Result<Option<Made>, DataError> {
    let found = super::portal::start(ctx, def, chunk, random)?;
    let Some(portal) = found.filter(|p| ctx.biome_allows(p.origin)) else {
        return Ok(None);
    };
    let template = format!("ruined_portal/{}", portal.name);
    let size = ctx.library.template(&template)?.size;
    Ok(Some(Made::of(portal_piece::piece(portal, size))))
}

/// The start of a nether fossil in `chunk`, if it can be there.
/// The biome is checked at the point, before the rotation and the template are drawn.
pub(super) fn fossil(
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
