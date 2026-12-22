//! The plaza, the paths, the rim lamps, the sign and the things players click.

use alloc::string::{String, ToString};

use loam::kit::blocktext::{self, Spacing};
use loam::kit::geom::{BlockPos, Facing};
use loam::kit::shapes::{self, Fill};

use super::model::Model;
use crate::layout::{BELL, BOARD, BOARDING_LAMP, DECK, RADIUS};

const PATH: &str = "minecraft:spruce_planks";

fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn floor(m: &mut Model) -> Result<(), String> {
    let ground = at(0, DECK, 0);
    // Paths to the tower, the sign, the dock and the machines.
    for (a, b) in [
        ((-1, -16), (1, 21)),
        ((-RADIUS, -1), (13, 1)),
        ((-13, 12), (15, 14)),
    ] {
        m.shape(
            shapes::cuboid(at(a.0, DECK, a.1), at(b.0, DECK, b.1), Fill::Solid),
            PATH,
        )?;
    }
    m.shape(
        shapes::cylinder(ground, 8.5, 1, Fill::Solid),
        "minecraft:polished_andesite",
    )?;
    m.shape(shapes::circle(ground, 8.5), "minecraft:waxed_cut_copper")?;
    m.shape(
        shapes::circle(ground, 4.5),
        "minecraft:waxed_weathered_cut_copper",
    )?;
    m.put(ground, "minecraft:glowstone");
    Ok(())
}

/// Lamp posts around the rim, with a gap at the dock in the west.
fn rim(m: &mut Model) -> Result<(), String> {
    let ring = shapes::circle(at(0, DECK + 1, 0), f64::from(RADIUS) - 1.0);
    let ring = ring.map_err(|e| e.to_string())?;
    for p in ring {
        if p.x < -20 && p.z.abs() < 5 {
            continue;
        }
        if (p.x + p.z).rem_euclid(7) == 0 {
            m.put(p, "minecraft:dark_oak_fence");
            m.put(p.offset(0, 1, 0), "minecraft:lantern");
        }
    }
    Ok(())
}

/// Lamp posts beside the paths.
fn lamps(m: &mut Model) {
    for (x, z) in [
        (3, -12),
        (-3, -12),
        (3, 10),
        (-3, 10),
        (3, 17),
        (-3, 17),
        (-12, -3),
        (-20, -3),
        (-20, 3),
        (-12, 3),
        (11, -3),
        (11, 3),
    ] {
        for y in 1..=3 {
            m.put(at(x, DECK + y, z), "minecraft:dark_oak_fence");
        }
        m.put(at(x, DECK + 4, z), "minecraft:lantern");
    }
}

/// The word LOAM in glowing letters on a framed board, read from the plaza.
fn sign(m: &mut Model) -> Result<(), String> {
    let text = "LOAM";
    let width = blocktext::width(text, Spacing::Proportional).map_err(|e| e.to_string())?;
    let width = i32::try_from(width).unwrap_or(0);
    let (z, top) = (23, DECK + 14);
    let (west, east) = (-(width / 2) - 2, width - width / 2 + 1);
    m.shape(
        shapes::cuboid(
            at(west, top - 9, z + 1),
            at(east, top + 2, z + 1),
            Fill::Solid,
        ),
        "minecraft:deepslate_tiles",
    )?;
    m.shape(
        shapes::edges(at(west, top - 9, z), at(east, top + 2, z)),
        "minecraft:waxed_copper_block",
    )?;
    // The reader looks south, so their left is the east.
    let top_left = at(width - width / 2 - 1, top, z);
    m.shape(
        blocktext::render(text, top_left, Facing::North, 1, Spacing::Proportional),
        "minecraft:sea_lantern",
    )?;
    for x in [west, east] {
        m.shape(
            shapes::line(at(x, DECK + 1, z), at(x, top - 10, z)),
            "minecraft:dark_oak_fence",
        )?;
    }
    Ok(())
}

fn fixtures(m: &mut Model) {
    m.put(
        BOARD,
        "minecraft:lectern[facing=south,has_book=false,powered=false]",
    );
    m.put(
        BELL,
        "minecraft:bell[attachment=floor,facing=north,powered=false]",
    );
    m.put(BOARDING_LAMP.offset(0, -1, 0), "minecraft:dark_oak_fence");
    m.put(
        BOARDING_LAMP,
        "minecraft:waxed_copper_bulb[lit=true,powered=false]",
    );
}

pub fn build(m: &mut Model) -> Result<(), String> {
    floor(m)?;
    rim(m)?;
    lamps(m);
    sign(m)?;
    fixtures(m);
    Ok(())
}
