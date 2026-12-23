//! The floating billboard south of the island: the name in lit letters, and under it the
//! panel where the lobby writes a greeting, held up by two small balloons.

use alloc::string::{String, ToString};

use orewyn::satchel::blocktext::{Font, Spacing};
use orewyn::satchel::geom::Facing;
use orewyn::satchel::shapes::{self, Fill};

use super::brush::{CHAIN, at};
use super::model::Model;
use crate::layout::{GREETING, GREETING_WIDTH};

/// The name, in letters that glow.
fn name(m: &mut Model) -> Result<(), String> {
    let text = "orewyn";
    let width = Font::classic()
        .width(text, Spacing::Proportional)
        .map_err(|e| e.to_string())?;
    let width = i32::try_from(width).unwrap_or(0);
    // The reader looks south, so their left is the east.
    let top_left = at(width - width / 2 - 1, GREETING.y + 11, GREETING.z);
    m.shape(
        Font::classic().render(text, top_left, Facing::North, 1, Spacing::Proportional),
        "minecraft:pearlescent_froglight[axis=y]",
    )
}

pub fn build(m: &mut Model) -> Result<(), String> {
    let (z, half) = (GREETING.z, GREETING_WIDTH / 2 + 1);
    let (low, high) = (GREETING.y - 9, GREETING.y + 13);
    m.fill(
        [-half, low, z + 1],
        [half, high, z + 1],
        "minecraft:deepslate_tiles",
    )?;
    let frame = |y0: i32, y1: i32| shapes::edges(at(-half - 1, y0, z), at(half + 1, y1, z));
    m.shape(frame(low - 1, high + 1), "minecraft:waxed_copper_block")?;
    m.shape(
        shapes::cuboid(
            at(-half, GREETING.y + 2, z),
            at(half, GREETING.y + 2, z),
            Fill::Solid,
        ),
        "minecraft:waxed_cut_copper",
    )?;
    name(m)?;
    // Lamps along the top and bottom.
    for x in (-half + 3..=half - 3).step_by(9) {
        m.put(at(x, low - 2, z), CHAIN);
        m.put(
            at(x, low - 3, z),
            "minecraft:lantern[hanging=true,waterlogged=false]",
        );
    }
    for x in [-half + 2, half - 2] {
        let centre = at(x, high + 12, z);
        m.shape(
            shapes::sphere(centre, 4.4, Fill::Hollow),
            "minecraft:white_terracotta",
        )?;
        m.shape(shapes::circle(centre, 4.4), "minecraft:orange_terracotta")?;
        for y in high + 2..centre.y - 3 {
            m.put(at(x, y, z), CHAIN);
        }
    }
    Ok(())
}
