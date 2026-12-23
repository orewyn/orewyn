//! The works: the copper boiler with its pipes, the smoking chimneys and the great gear.

use alloc::string::{String, ToString};

use loam::kit::geom::{BlockPos, Vec3};
use loam::kit::patterns;
use loam::kit::shapes::{self, Fill};

use super::model::Model;
use crate::layout::{BOILER, CHIMNEYS, DECK, GEAR};

fn boiler(m: &mut Model) -> Result<(), String> {
    m.shape(
        shapes::cylinder(BOILER.offset(0, -4, 0), 3.0, 1, Fill::Solid),
        "minecraft:bricks",
    )?;
    m.shape(
        shapes::sphere(BOILER, 3.6, Fill::Hollow),
        "minecraft:waxed_copper_block",
    )?;
    m.shape(
        shapes::circle(BOILER, 3.6),
        "minecraft:waxed_oxidized_copper",
    )?;
    m.put(BOILER.offset(0, -3, 0), "minecraft:shroomlight");
    // A pipe from the top of the boiler over to the chimneys.
    let [(chimney, _), _] = CHIMNEYS;
    let (up, over) = (
        BOILER.offset(0, 7, 0),
        BlockPos::new(chimney.x, BOILER.y + 7, chimney.z),
    );
    for (a, b) in [(BOILER.offset(0, 4, 0), up), (up, over)] {
        m.shape(shapes::line(a, b), "minecraft:waxed_weathered_copper_grate")?;
    }
    Ok(())
}

fn chimneys(m: &mut Model) -> Result<(), String> {
    for (base, height) in CHIMNEYS {
        m.shape(
            shapes::cylinder(base, 1.6, height, Fill::Hollow),
            "minecraft:bricks",
        )?;
        let top = base.offset(0, i32::try_from(height).unwrap_or(0), 0);
        m.shape(shapes::circle(top, 1.6), "minecraft:polished_blackstone")?;
        m.put(
            top,
            "minecraft:campfire[facing=north,lit=true,signal_fire=true,waterlogged=false]",
        );
        m.put(top.offset(0, -1, 0), "minecraft:hay_block");
    }
    Ok(())
}

/// A wheel that faces the plaza, with eight teeth and spokes. The points of a `loam::kit`
/// circle lie flat, so they are stood upright here.
fn gear(m: &mut Model) -> Result<(), String> {
    let upright = |p: Vec3, z: i32| {
        let near = |v: f64| {
            #[allow(clippy::cast_possible_truncation, reason = "a few blocks from 0")]
            let block = (v + 0.5 + 64.0) as i32 - 64;
            block
        };
        BlockPos::new(GEAR.x + near(p.x), GEAR.y + near(p.z), z)
    };
    let points = |radius, count| {
        patterns::circle(Vec3::new(0.0, 0.0, 0.0), radius, count).map_err(|e| e.to_string())
    };
    for p in points(5.0, 64)? {
        m.put(upright(p, GEAR.z), "minecraft:waxed_exposed_cut_copper");
    }
    for p in points(6.0, 8)? {
        m.put(upright(p, GEAR.z), "minecraft:waxed_exposed_cut_copper");
    }
    for p in points(4.0, 4)? {
        m.shape(
            shapes::line(GEAR, upright(p, GEAR.z)),
            "minecraft:dark_oak_planks",
        )?;
    }
    m.put(GEAR, "minecraft:gold_block");
    let foot = BlockPos::new(GEAR.x, DECK + 1, GEAR.z - 1);
    m.shape(
        shapes::line(foot, GEAR.offset(0, 0, -1)),
        "minecraft:polished_deepslate",
    )?;
    Ok(())
}

pub fn build(m: &mut Model) -> Result<(), String> {
    boiler(m)?;
    chimneys(m)?;
    gear(m)
}
