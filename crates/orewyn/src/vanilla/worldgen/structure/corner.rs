//! Woodland mansions and end cities: the generation point, at the lowest corner of a small box,
//! and the pieces that grow from it.

use crate::vanilla::worldgen::math::java;
use std::rc::Rc;

use super::context::{Context, Detail};
use super::data::StructureDef;
use super::end_city;
use super::generate::{Made, lowest_y};
use super::geom::{Pos, Rotation};
use super::mansion;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// A woodland mansion or an end city with its pieces.
pub(super) fn on_corner(
    ctx: &Context<'_>,
    def: &StructureDef,
    chunk: (i32, i32),
    mut random: LegacyRandom,
) -> Result<Option<Made>, DataError> {
    let found = on_lowest_corner(ctx, chunk, &mut random);
    let Some((point, rotation)) = found.filter(|&(p, _)| ctx.biome_allows(p)) else {
        return Ok(None);
    };
    let mut made = Made {
        point: Some(point),
        ..Made::default()
    };
    if ctx.detail == Detail::Point {
        return Ok(Some(made));
    }
    if def.kind == "end_city" {
        made.pieces = end_city::layout(ctx.library, point, rotation, random)?;
    } else {
        made.pieces = mansion::layout(ctx.library, point, rotation, random)?;
        made.after_place = Some(Rc::new(mansion::Foundation));
    }
    Ok(Some(made))
}

/// The point of a woodland mansion and of an end city: the lowest corner of a 5 by 5 box
/// turned by a drawn rotation, from Y 60 up.
fn on_lowest_corner(
    ctx: &Context<'_>,
    (cx, cz): (i32, i32),
    random: &mut LegacyRandom,
) -> Option<(Pos, Rotation)> {
    let (x, z) = (cx * 16 + 7, cz * 16 + 7);
    let rotation = Rotation::ALL[java::index(random.next_int_bounded(4))];
    let size = match rotation {
        Rotation::None => (5, 5),
        Rotation::Clockwise90 => (-5, 5),
        Rotation::Clockwise180 => (-5, -5),
        Rotation::Counterclockwise90 => (5, -5),
    };
    if !ctx.may_allow_over_surface(x, z, -1) {
        return None;
    }
    let y = lowest_y(ctx, x, z, size);
    (y >= 60).then_some(([x, y, z], rotation))
}
