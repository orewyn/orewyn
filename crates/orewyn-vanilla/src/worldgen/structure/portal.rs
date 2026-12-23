//! The generation point of a ruined portal, which draws its template before its height.

use std::rc::Rc;

use serde_json::Value;

use super::context::Context;
use super::data::StructureDef;
use super::generate::solid_and_filled;
use super::geom::{Pos, Rotation};
use super::heights::Surface;
use crate::worldgen::data::DataError;
use crate::worldgen::random::{LegacyRandom, RandomSource};
use crate::worldgen::terrain::NoiseColumn;

fn choose<'a>(setups: &'a [Value], random: &mut LegacyRandom) -> Option<&'a Value> {
    if setups.len() < 2 {
        return setups.first();
    }
    let weight = |s: &Value| s["weight"].as_f64().unwrap_or(0.0) as f32;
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

/// `findGenerationPoint` of a ruined portal.
pub(super) fn point(
    ctx: &Context<'_>,
    def: &StructureDef,
    (cx, cz): (i32, i32),
    random: &mut LegacyRandom,
) -> Result<Option<Pos>, DataError> {
    let setups = def.json["setups"].as_array().map_or(&[][..], Vec::as_slice);
    let Some(setup) = choose(setups, random) else {
        return Ok(None);
    };
    let air = setup["air_pocket_probability"].as_f64().unwrap_or(0.0) as f32;
    let air_pocket = air != 0.0 && (air >= 1.0 || random.next_float() < air);
    let name = if random.next_float() < 0.05 {
        format!(
            "ruined_portal/giant_portal_{}",
            random.next_int_bounded(3) + 1
        )
    } else {
        format!("ruined_portal/portal_{}", random.next_int_bounded(10) + 1)
    };
    let size = ctx.library.template(&name)?.size;
    let rotation = Rotation::ALL[random.next_int_bounded(4) as usize];
    let mirrored = random.next_float() >= 0.5;
    let pivot = [size[0] / 2, 0, size[2] / 2];
    // The template box: mirrored in X (`FRONT_BACK`), then turned about the pivot.
    let turn = |p: Pos| {
        let [x, y, z] = if mirrored { [-p[0], p[1], p[2]] } else { p };
        let (dx, dz) = (x - pivot[0], z - pivot[2]);
        let [rx, _, rz] = rotation.apply([dx, 0, dz]);
        [rx + pivot[0] + cx * 16, y, rz + pivot[2] + cz * 16]
    };
    let bbox = super::geom::BBox::from_corners(turn([0; 3]), turn(size.map(|v| v - 1)));
    let center = [0, 2].map(|a| bbox.min[a] + (bbox.max[a] - bbox.min[a] + 1) / 2);
    let placement = setup["placement"].as_str().unwrap_or_default();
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
    let mut between = |min: i32, max: i32| {
        if min < max {
            random.next_int_between_inclusive(min, max)
        } else {
            max
        }
    };
    let mut y = match placement {
        "in_mountain" => between(70, surface_y - span),
        "underground" => between(lowest, surface_y - span),
        "partly_buried" => surface_y - span + random.next_int_between_inclusive(2, 8),
        "in_nether" if air_pocket => random.next_int_between_inclusive(32, 100),
        "in_nether" if random.next_float() < 0.5 => random.next_int_between_inclusive(27, 29),
        "in_nether" => random.next_int_between_inclusive(29, 100),
        _ => surface_y,
    };
    let corners = [
        (bbox.min[0], bbox.min[2]),
        (bbox.max[0], bbox.min[2]),
        (bbox.min[0], bbox.max[2]),
        (bbox.max[0], bbox.max[2]),
    ];
    let columns = corners.map(|(x, z)| ctx.heights.column(ctx.terrain, x, z));
    y = settle(&columns, placement == "on_ocean_floor", y, lowest);
    Ok(Some([cx * 16, y, cz * 16]))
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
