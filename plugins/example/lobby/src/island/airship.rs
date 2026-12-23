//! The moored airship: the dock, a planked hull with a stern cabin and propellers, and a
//! striped envelope above it.

use alloc::string::String;

use orewyn::satchel::shapes;

use super::brush::{CHAIN, LANTERN, at, lamp_post, slab, stairs};
use super::model::Model;
use crate::layout::{BALLOON, CLOCK, CLOCK_WIDTH, DECK};

/// The stern and the bow, as x.
const STERN: i32 = -64;
const BOW: i32 = -43;

/// Half the width of the hull at `x`.
fn beam(x: i32) -> i32 {
    match BOW - x {
        0 => 0,
        1 | 2 => 1,
        3 | 4 => 2,
        5 | 6 => 3,
        _ if x - STERN < 2 => 3,
        _ => 4,
    }
}

fn hull(m: &mut Model) {
    for x in STERN..=BOW {
        let half = beam(x);
        for z in -half..=half {
            m.put(at(x, DECK, z), "minecraft:spruce_planks");
        }
        // Planking that tucks in towards a copper keel.
        for (down, narrower) in [(1, 0), (2, 1), (3, 2), (4, 4)] {
            let w = (half - narrower).max(0);
            let skin = if down == 2 {
                "minecraft:waxed_cut_copper"
            } else {
                "minecraft:dark_oak_planks"
            };
            for z in -w..=w {
                m.put(
                    at(x, DECK - down, z),
                    if down == 4 {
                        "minecraft:waxed_copper_block"
                    } else {
                        skin
                    },
                );
            }
            if w < half {
                m.put(
                    at(x, DECK - down, -w - 1),
                    &stairs("dark_oak", "south", true),
                );
                m.put(
                    at(x, DECK - down, w + 1),
                    &stairs("dark_oak", "north", true),
                );
            }
        }
        // The gunwale and its rail.
        for side in [-1, 1] {
            let z = side * half;
            m.put(at(x, DECK + 1, z), "minecraft:dark_oak_fence");
            if x % 6 == 0 {
                m.put(at(x, DECK + 2, z), LANTERN);
            }
        }
    }
    // A bowsprit with a lamp.
    for x in BOW + 1..=BOW + 2 {
        m.put(at(x, DECK - 1, 0), "minecraft:dark_oak_fence");
    }
    m.put(
        at(BOW + 2, DECK - 2, 0),
        "minecraft:lantern[hanging=true,waterlogged=false]",
    );
}

fn cabin(m: &mut Model) -> Result<(), String> {
    let (x0, x1) = (STERN + 1, STERN + 6);
    m.fill(
        [x0, DECK + 1, -3],
        [x1, DECK + 3, 3],
        "minecraft:spruce_planks",
    )?;
    m.fill(
        [x0 + 1, DECK + 1, -2],
        [x1 - 1, DECK + 3, 2],
        "minecraft:air",
    )?;
    for x in [x0 + 2, x0 + 3] {
        for z in [-3, 3] {
            m.put(at(x, DECK + 2, z), "minecraft:glass_pane");
        }
    }
    m.fill([x1, DECK + 1, -1], [x1, DECK + 2, 1], "minecraft:air")?;
    for x in x0 - 1..=x1 + 1 {
        for z in -4..=4 {
            let edge = x == x0 - 1 || x == x1 + 1 || z == -4 || z == 4;
            m.put(
                at(x, DECK + 4, z),
                &if edge {
                    slab("dark_oak", false)
                } else {
                    slab("waxed_oxidized_cut_copper", false)
                },
            );
        }
    }
    m.put(
        at(x0 + 3, DECK + 3, 0),
        "minecraft:lantern[hanging=true,waterlogged=false]",
    );
    Ok(())
}

/// A propeller on each side of the stern.
fn propellers(m: &mut Model) {
    for z in [-6_i32, 6] {
        let x = STERN + 1;
        m.put(
            at(x, DECK - 1, z - z.signum()),
            "minecraft:waxed_copper_block",
        );
        m.put(at(x, DECK - 1, z), "minecraft:waxed_chiseled_copper");
        for d in 1..=3 {
            for (dy, dz) in [(d, 0), (-d, 0), (0, d), (0, -d)] {
                m.add(at(x - 1, DECK - 1 + dy, z + dz), "minecraft:iron_bars");
            }
        }
        m.put(at(x - 1, DECK - 1, z), "minecraft:polished_blackstone");
    }
}

/// An ellipsoid of canvas with copper ribs and a band round the middle, and tail fins.
fn envelope(m: &mut Model) {
    let (rx, ry, rz) = (14_i32, 8_i32, 8_i32);
    let inside = |dx: i32, dy: i32, dz: i32| {
        let scale = rx * rx * ry * ry;
        dx * dx * ry * ry + (dy * dy + dz * dz) * rx * rx <= scale + scale / 12
    };
    for dx in -rx..=rx {
        for dy in -ry..=ry {
            for dz in -rz..=rz {
                let skin = inside(dx, dy, dz)
                    && !(inside(dx.abs() + 1, dy, dz)
                        && inside(dx, dy.abs() + 1, dz)
                        && inside(dx, dy, dz.abs() + 1));
                if !skin {
                    continue;
                }
                let block = if dx.rem_euclid(7) == 0 {
                    "minecraft:waxed_cut_copper"
                } else if dy == 0 {
                    "minecraft:brown_wool"
                } else if (dy * 2).abs() <= dz.abs() {
                    "minecraft:orange_terracotta"
                } else {
                    "minecraft:white_terracotta"
                };
                m.put(BALLOON.offset(dx, dy, dz), block);
            }
        }
    }
    // Fins: a tail above, below and to each side.
    for d in 0..6 {
        let x = -rx - 2 + d;
        for h in 0..=6 - d {
            for (dy, dz) in [(h + 2, 0), (-h - 2, 0), (0, h + 2), (0, -h - 2)] {
                m.add(BALLOON.offset(x, dy, dz), "minecraft:red_wool");
            }
        }
    }
    m.put(BALLOON.offset(rx + 1, 0, 0), "minecraft:waxed_copper_block");
    m.put(
        BALLOON.offset(rx + 2, 0, 0),
        "minecraft:lightning_rod[facing=east,powered=false,waterlogged=false]",
    );
}

/// The board that the lobby writes the countdown on, framed, on two posts.
fn clock(m: &mut Model) -> Result<(), String> {
    let low_right = CLOCK.offset(0, -7, 1 - CLOCK_WIDTH);
    m.fill(
        [CLOCK.x, low_right.y, low_right.z],
        [CLOCK.x, CLOCK.y, CLOCK.z],
        "minecraft:deepslate_tiles",
    )?;
    m.shape(
        shapes::edges(CLOCK.offset(0, 1, 1), low_right.offset(0, -1, -1)),
        "minecraft:waxed_copper_block",
    )?;
    for z in [CLOCK.z + 1, low_right.z - 1] {
        for y in DECK + 1..low_right.y - 1 {
            m.put(at(CLOCK.x, y, z), "minecraft:polished_blackstone_wall");
        }
        m.put(at(CLOCK.x, CLOCK.y + 2, z), LANTERN);
    }
    Ok(())
}

pub fn build(m: &mut Model) -> Result<(), String> {
    // The dock: planks from the island to the ship, with rails.
    m.fill(
        [BOW + 1, DECK, -2],
        [-33, DECK, 2],
        "minecraft:spruce_planks",
    )?;
    for x in BOW + 1..=-35 {
        for z in [-2, 2] {
            m.put(at(x, DECK + 1, z), "minecraft:dark_oak_fence");
            m.put(at(x, DECK - 1, z), &slab("dark_oak", true));
        }
    }
    lamp_post(m, -35, DECK + 1, -3, true);
    lamp_post(m, -35, DECK + 1, 3, true);
    clock(m)?;
    hull(m);
    cabin(m)?;
    propellers(m);
    envelope(m);
    // Chains hold the hull under the envelope.
    for x in [-60, -54, -48] {
        for z in [-4, 4] {
            for y in DECK + 2..BALLOON.y - 4 {
                m.add(at(x, y, z), CHAIN);
            }
        }
    }
    Ok(())
}
