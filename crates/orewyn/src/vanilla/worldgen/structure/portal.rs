//! The start of a ruined portal (`RuinedPortalStructure`), which draws its template before its
//! height.

use crate::vanilla::worldgen::math::java;
use std::rc::Rc;

use serde_json::Value;

use super::context::Context;
use super::data::{StructureDef, read_json};
use super::generate::solid_and_filled;
use super::geom::{Mirror, Pos, Rotation};
use super::heights::Surface;
use super::json::path;
use crate::vanilla::worldgen::biome::BiomeTemperature;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::template_piece::pivoted_box;
use crate::vanilla::worldgen::features::template_piece::ruined_portal::{Portal, Properties};
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};
use crate::vanilla::worldgen::terrain::NoiseColumn;

fn choose<'a>(setups: &'a [Value], random: &mut LegacyRandom) -> Option<&'a Value> {
    if setups.len() < 2 {
        return setups.first();
    }
    let weight = |s: &Value| java::d2f(s["weight"].as_f64().unwrap_or(0.0));
    let total: f32 = setups.iter().map(weight).sum();
    let mut pick = random.next_float();
    for s in setups {
        pick -= weight(s) / total;
        if pick < 0.0 {
            return Some(s);
        }
    }
    None
}

/// `RuinedPortalPiece.VerticalPlacement`, by its saved name.
const PLACEMENTS: [&str; 6] = [
    "on_land_surface",
    "partly_buried",
    "on_ocean_floor",
    "in_mountain",
    "underground",
    "in_nether",
];

/// The template of a portal: one of ten small ones, or in one of twenty one of three giants.
fn draw_name(random: &mut LegacyRandom) -> String {
    if random.next_float() < 0.05 {
        format!("giant_portal_{}", random.next_int_bounded(3) + 1)
    } else {
        format!("portal_{}", random.next_int_bounded(10) + 1)
    }
}

/// The height a portal is drawn at before it settles, from the surface under it, the height
/// of its box and the lowest Y.
fn draw_height(
    random: &mut LegacyRandom,
    placement: &str,
    air_pocket: bool,
    (surface_y, span, lowest): (i32, i32, i32),
) -> i32 {
    let mut between = |min: i32, max: i32| {
        if min < max {
            random.next_int_between_inclusive(min, max)
        } else {
            max
        }
    };
    match placement {
        "in_mountain" => between(70, surface_y - span),
        "underground" => between(lowest, surface_y - span),
        "partly_buried" => surface_y - span + random.next_int_between_inclusive(2, 8),
        "in_nether" if air_pocket => random.next_int_between_inclusive(32, 100),
        "in_nether" if random.next_float() < 0.5 => random.next_int_between_inclusive(27, 29),
        "in_nether" => random.next_int_between_inclusive(29, 100),
        _ => surface_y,
    }
}

/// `findGenerationPoint` of a ruined portal.
pub(super) fn start(
    ctx: &Context<'_>,
    def: &StructureDef,
    (cx, cz): (i32, i32),
    random: &mut LegacyRandom,
) -> Result<Option<Portal>, DataError> {
    let setups = def.json["setups"].as_array().map_or(&[][..], Vec::as_slice);
    let Some(setup) = choose(setups, random) else {
        return Ok(None);
    };
    let air = java::d2f(setup["air_pocket_probability"].as_f64().unwrap_or(0.0));
    let air_pocket = air != 0.0 && (air >= 1.0 || random.next_float() < air);
    let name = draw_name(random);
    let size = ctx.library.template(&format!("ruined_portal/{name}"))?.size;
    let rotation = Rotation::ALL[java::index(random.next_int_bounded(4))];
    let mirror = if random.next_float() < 0.5 {
        Mirror::None
    } else {
        Mirror::FrontBack
    };
    let pivot = [size[0] / 2, 0, size[2] / 2];
    let at_surface = [cx * 16, 0, cz * 16];
    let bbox = pivoted_box(at_surface, size, mirror, rotation, pivot);
    let center = [0, 2].map(|a| bbox.min[a] + (bbox.max[a] - bbox.min[a] + 1) / 2);
    let named = setup["placement"].as_str().unwrap_or_default();
    let Some(placement) = PLACEMENTS.into_iter().find(|p| *p == named) else {
        return Err(DataError::invalid(format!("portal placement {named}")));
    };
    let surface = if placement == "on_ocean_floor" {
        Surface::OceanFloor
    } else {
        Surface::World
    };
    let span = bbox.y_span();
    // The portal ends between `span` under the lowest surface and 8 over the highest, or at
    // a drawn height of 100 at most.
    let free = ctx.first_free_range();
    let reach = (free.0 - 1 - span, (free.1 + 7).max(100));
    // The lowest Y a portal is pushed down to.
    let lowest = ctx.level().0 + 15;
    if !ctx.may_allow(cx * 16, cz * 16, reach) {
        return Ok(None);
    }
    let surface_y = ctx
        .heights
        .first_free(ctx.terrain, center[0], center[1], surface)
        - 1;
    let heights = (surface_y, span, lowest);
    let mut y = draw_height(random, placement, air_pocket, heights);
    let corners = [
        (bbox.min[0], bbox.min[2]),
        (bbox.max[0], bbox.min[2]),
        (bbox.min[0], bbox.max[2]),
        (bbox.max[0], bbox.max[2]),
    ];
    let columns = corners.map(|(x, z)| ctx.heights.column(ctx.terrain, x, z));
    y = settle(&columns, placement == "on_ocean_floor", y, lowest);
    let origin = [cx * 16, y, cz * 16];
    let flag = |key: &str| setup[key].as_bool().unwrap_or(false);
    let properties = Properties {
        cold: flag("can_be_cold") && is_cold(ctx, origin)?,
        mossiness: java::d2f(setup["mossiness"].as_f64().unwrap_or(0.0)),
        air_pocket,
        overgrown: flag("overgrown"),
        vines: flag("vines"),
        replace_with_blackstone: flag("replace_with_blackstone"),
    };
    Ok(Some(Portal {
        origin,
        name,
        rotation,
        mirror,
        pivot,
        placement,
        properties,
    }))
}

/// `Biome.coldEnoughToSnow` of the biome at `at`.
fn is_cold(ctx: &Context<'_>, at @ [x, y, z]: Pos) -> Result<bool, DataError> {
    let biome = ctx.terrain.biome_at_quart(x >> 2, y >> 2, z >> 2);
    let file = ctx
        .library
        .root
        .join(format!("worldgen/biome/{}.json", path(&biome)));
    let temperature = BiomeTemperature::from_json(&read_json(&file)?)
        .map_err(|e| DataError::invalid(format!("biome {biome} at {at:?}: {e}")))?;
    let sea = ctx.terrain.anchors().sea_level;
    Ok(temperature.cold_enough_to_snow(x, y, z, sea))
}

/// `findSuitableY`: down from `y` to where three of the four corners stand on something.
fn settle(columns: &[Rc<NoiseColumn>; 4], floor: bool, mut y: i32, lowest: i32) -> i32 {
    while y > lowest {
        let standing = columns.iter().filter(|c| {
            let cell = usize::try_from(y - c.min_block_y)
                .ok()
                .and_then(|i| c.cells.get(i));
            let (solid, filled) = solid_and_filled(cell);
            if floor { solid } else { filled }
        });
        if standing.count() >= 3 {
            break;
        }
        y -= 1;
    }
    y
}
