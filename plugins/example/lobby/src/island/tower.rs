//! The clock tower: a hollow drum with copper bands, a clock face and a pointed roof.

use alloc::string::String;

use loam::kit::shapes::{self, Fill};

use super::model::Model;
use crate::layout::TOWER;

const HEIGHT: i32 = 18;

pub fn build(m: &mut Model) -> Result<(), String> {
    m.shape(
        shapes::cylinder(TOWER, 4.5, HEIGHT.unsigned_abs(), Fill::Hollow),
        "minecraft:deepslate_bricks",
    )?;
    for y in [0, 6, 17] {
        m.shape(
            shapes::circle(TOWER.offset(0, y, 0), 4.5),
            "minecraft:waxed_cut_copper",
        )?;
    }
    // A door to the south, two wide enough to walk in.
    m.shape(
        shapes::cuboid(TOWER.offset(-1, 0, 4), TOWER.offset(1, 3, 4), Fill::Solid),
        "minecraft:air",
    )?;
    // The clock face, with hands at ten past ten.
    let face = TOWER.offset(0, 12, 5);
    m.shape(
        shapes::cuboid(face.offset(-2, -2, 0), face.offset(2, 2, 0), Fill::Solid),
        "minecraft:smooth_quartz",
    )?;
    m.shape(
        shapes::edges(face.offset(-3, -3, 0), face.offset(3, 3, 0)),
        "minecraft:gold_block",
    )?;
    for tip in [face.offset(-2, 1, 0), face.offset(2, 2, 0)] {
        m.shape(shapes::line(face, tip), "minecraft:black_concrete")?;
    }
    // The roof: rings that shrink to a point, then a lightning rod.
    for (layer, radius) in [5.5, 4.5, 3.5, 2.5, 1.5].into_iter().enumerate() {
        let y = HEIGHT + i32::try_from(layer).unwrap_or(0);
        m.shape(
            shapes::cylinder(TOWER.offset(0, y, 0), radius, 1, Fill::Solid),
            "minecraft:waxed_oxidized_cut_copper",
        )?;
    }
    m.put(
        TOWER.offset(0, HEIGHT + 5, 0),
        "minecraft:waxed_copper_block",
    );
    m.put(TOWER.offset(0, HEIGHT + 6, 0), "minecraft:lightning_rod");
    m.put(TOWER.offset(0, 5, 0), "minecraft:glowstone");
    Ok(())
}
