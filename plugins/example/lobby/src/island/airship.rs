//! The moored airship: a dock, a gondola read from a schematic, and a balloon.

use alloc::collections::BTreeSet;
use alloc::string::{String, ToString};

use loam::kit::geom::BlockPos;
use loam::kit::schematic::Schematic;
use loam::kit::shapes::{self, Fill};

use super::model::Model;
use crate::layout::{BALLOON, CLOCK, CLOCK_WIDTH, DECK, RADIUS};

/// A Sponge schematic, as `WorldEdit` saves it. Replace the file to change the ship.
const GONDOLA: &[u8] = include_bytes!("../../assets/gondola.schem");
/// The lowest north-west corner of the gondola.
const MOORING: BlockPos = BlockPos::new(-51, DECK, -3);

fn gondola(m: &mut Model) -> Result<(), String> {
    let ship = Schematic::read(GONDOLA).map_err(|e| e.to_string())?;
    let [dx, dy, dz] = ship.offset;
    // The schematic names its states as text; the model keeps only names it knows.
    for (p, state) in ship.blocks().filter(|(_, s)| *s != "minecraft:air") {
        if let Some(known) = KNOWN.iter().find(|k| **k == state) {
            m.put(MOORING.offset(p.x + dx, p.y + dy, p.z + dz), known);
        }
    }
    Ok(())
}

/// The block states that the gondola may use.
const KNOWN: [&str; 8] = [
    "minecraft:dark_oak_planks",
    "minecraft:spruce_planks",
    "minecraft:dark_oak_fence",
    "minecraft:waxed_cut_copper",
    "minecraft:glass",
    "minecraft:lantern",
    "minecraft:barrel[facing=up,open=false]",
    "minecraft:lightning_rod[facing=west,powered=false,waterlogged=false]",
];

/// A cigar along x: a row of balls that grow and shrink, keeping only the skin.
fn balloon(m: &mut Model) -> Result<(), String> {
    let mut solid = BTreeSet::new();
    for (step, radius) in [2.5, 4.0, 5.0, 5.5, 5.5, 5.5, 5.0, 4.0, 2.5]
        .into_iter()
        .enumerate()
    {
        let centre = BALLOON.offset(i32::try_from(step).unwrap_or(0) * 2 - 8, 0, 0);
        solid.extend(shapes::sphere(centre, radius, Fill::Solid).map_err(|e| e.to_string())?);
    }
    let inside = |p: BlockPos| solid.contains(&p);
    for p in &solid {
        let p = *p;
        let skin = [
            (1, 0, 0),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ]
        .iter()
        .any(|(x, y, z)| !inside(p.offset(*x, *y, *z)));
        if skin {
            let band = (p.x - BALLOON.x).rem_euclid(5) == 0;
            m.put(
                p,
                if band {
                    "minecraft:waxed_copper_block"
                } else {
                    "minecraft:brown_wool"
                },
            );
        }
    }
    Ok(())
}

/// The board that the lobby writes the countdown on, framed, on two posts.
fn clock(m: &mut Model) -> Result<(), String> {
    let low_right = CLOCK.offset(0, -7, 1 - CLOCK_WIDTH);
    m.shape(
        shapes::cuboid(CLOCK, low_right, Fill::Solid),
        "minecraft:deepslate_tiles",
    )?;
    m.shape(
        shapes::edges(CLOCK.offset(0, 1, 1), low_right.offset(0, -1, -1)),
        "minecraft:waxed_copper_block",
    )?;
    for z in [CLOCK.z + 1, low_right.z - 1] {
        m.shape(
            shapes::line(
                BlockPos::new(CLOCK.x, DECK + 1, z),
                BlockPos::new(CLOCK.x, low_right.y - 2, z),
            ),
            "minecraft:dark_oak_fence",
        )?;
    }
    Ok(())
}

pub fn build(m: &mut Model) -> Result<(), String> {
    // The dock: planks from the rim to the ship, with rails.
    let (west, east) = (-40, -RADIUS);
    m.shape(
        shapes::cuboid(
            BlockPos::new(west, DECK, -2),
            BlockPos::new(east, DECK, 2),
            Fill::Solid,
        ),
        "minecraft:spruce_planks",
    )?;
    for z in [-2, 2] {
        m.shape(
            shapes::line(
                BlockPos::new(west, DECK + 1, z),
                BlockPos::new(east, DECK + 1, z),
            ),
            "minecraft:dark_oak_fence",
        )?;
    }
    clock(m)?;
    gondola(m)?;
    balloon(m)?;
    // Chains hold the gondola under the balloon.
    for x in [-49, -42] {
        for z in [-3, 3] {
            m.shape(
                shapes::line(
                    BlockPos::new(x, DECK + 3, z),
                    BlockPos::new(x, BALLOON.y - 4, z),
                ),
                "minecraft:iron_chain[axis=y,waterlogged=false]",
            )?;
        }
    }
    Ok(())
}
