//! The clock tower: a buttressed stone shaft, a copper clock stage with a face on each side,
//! and a stepped copper spire.

use alloc::string::String;

use super::brush::{HANGING, at, mix, stairs, trapdoor};
use super::model::Model;
use crate::layout::TOWER;

/// Calls `put` for each column on the edge of a square, with the side that it is on.
pub fn ring(cx: i32, cz: i32, half: i32, mut put: impl FnMut(i32, i32, &'static str)) {
    for d in -half..=half {
        put(cx + d, cz - half, "north");
        put(cx + d, cz + half, "south");
        if d.abs() != half {
            put(cx - half, cz + d, "west");
            put(cx + half, cz + d, "east");
        }
    }
}

/// The direction from a side back towards the middle: where roof stairs rise to.
pub fn inward(side: &str) -> &'static str {
    match side {
        "north" => "south",
        "south" => "north",
        "west" => "east",
        _ => "west",
    }
}

/// A moulding that juts out one block: upside-down stairs under a lip of slabs.
pub fn cornice(m: &mut Model, (cx, y, cz): (i32, i32, i32), half: i32, material: &str) {
    ring(cx, cz, half + 1, |x, z, side| {
        m.put(at(x, y, z), &stairs(material, inward(side), true));
    });
}

fn shaft(m: &mut Model, (cx, y, cz): (i32, i32, i32)) {
    for dy in 0..16 {
        ring(cx, cz, 4, |x, z, _| {
            let p = at(x, y + dy, z);
            let corner = (x - cx).abs() == 4 && (z - cz).abs() == 4;
            let block = if corner || (x - cx).abs() == 3 && (z - cz).abs() == 4 {
                "minecraft:polished_deepslate"
            } else {
                mix(
                    p,
                    &[
                        "minecraft:deepslate_bricks",
                        "minecraft:deepslate_bricks",
                        "minecraft:cracked_deepslate_bricks",
                    ],
                )
            };
            m.put(p, block);
        });
    }
    // Buttresses at the corners, which step back as they rise.
    for (sx, sz) in [(-1, -1), (-1, 1), (1, -1), (1, 1)] {
        for (out, height, face) in [(5, 9, true), (5, 9, false)] {
            let (x, z) = if face {
                (cx + sx * out, cz + sz * 4)
            } else {
                (cx + sx * 4, cz + sz * out)
            };
            let facing = match (face, sx, sz) {
                (true, -1, _) => "east",
                (true, _, _) => "west",
                (false, _, -1) => "south",
                _ => "north",
            };
            for dy in 0..height {
                m.put(at(x, y + dy, z), "minecraft:polished_blackstone_bricks");
            }
            m.put(
                at(x, y + height, z),
                &stairs("polished_blackstone_brick", facing, false),
            );
        }
    }
}

/// Lit windows on every side but the door's, set into the wall.
fn windows(m: &mut Model, (cx, y, cz): (i32, i32, i32)) {
    for (dx, dz, side) in [
        (0, 1, "south"),
        (0, -1, "north"),
        (1, 0, "east"),
        (-1, 0, "west"),
    ] {
        for base in [6, 11] {
            if side == "south" && base == 6 {
                continue;
            }
            for dy in 0..3 {
                let (x, z) = (cx + dx * 4, cz + dz * 4);
                m.put(at(x, y + base + dy, z), "minecraft:orange_stained_glass");
                m.put(at(x - dx, y + base + dy, z - dz), "minecraft:shroomlight");
            }
            let (x, z) = (cx + dx * 5, cz + dz * 5);
            m.put(
                at(x, y + base - 1, z),
                &stairs("polished_blackstone_brick", inward(side), true),
            );
            m.put(
                at(x, y + base + 3, z),
                &trapdoor("waxed_copper", side, false, false),
            );
        }
    }
}

/// The arched door towards the plaza.
fn door(m: &mut Model, (cx, y, cz): (i32, i32, i32)) -> Result<(), String> {
    let z = cz + 4;
    m.fill([cx - 1, y, z], [cx + 1, y + 3, z], "minecraft:air")?;
    m.put(
        at(cx - 1, y + 3, z),
        &stairs("polished_blackstone_brick", "west", true),
    );
    m.put(
        at(cx + 1, y + 3, z),
        &stairs("polished_blackstone_brick", "east", true),
    );
    m.put(at(cx, y + 4, z), "minecraft:chiseled_polished_blackstone");
    for side in [-2, 2] {
        m.put(at(cx + side, y + 3, z + 1), "minecraft:dark_oak_fence");
        m.put(at(cx + side, y + 2, z + 1), HANGING);
    }
    m.put(at(cx, y + 3, cz), HANGING);
    Ok(())
}

/// One clock face on the side `(dx, dz)` of the upper stage, at three o'clock.
fn face(m: &mut Model, (cx, y, cz): (i32, i32, i32), (dx, dz): (i32, i32)) {
    for u in -3_i32..=3 {
        for v in -3_i32..=3 {
            let d2 = u * u + v * v;
            let (x, z) = (cx + dx * 4 + dz * u, cz + dz * 4 - dx * u);
            let block = if d2 > 13 {
                continue;
            } else if d2 > 8 {
                "minecraft:gold_block"
            } else if (u == 0 && (0..=2).contains(&v)) || (v == 0 && (0..=2).contains(&u)) {
                "minecraft:black_concrete"
            } else {
                "minecraft:smooth_quartz"
            };
            m.put(at(x, y + v, z), block);
        }
    }
}

fn clock_stage(m: &mut Model, (cx, y, cz): (i32, i32, i32)) {
    for dy in 0..8 {
        ring(cx, cz, 4, |x, z, _| {
            let corner = (x - cx).abs() == 4 && (z - cz).abs() == 4;
            let block = if corner {
                "minecraft:waxed_copper_block"
            } else {
                "minecraft:waxed_cut_copper"
            };
            m.put(at(x, y + dy, z), block);
        });
    }
    for side in [(0, 1), (0, -1), (1, 0), (-1, 0)] {
        face(m, (cx, y + 4, cz), side);
    }
}

fn spire(m: &mut Model, (cx, y, cz): (i32, i32, i32)) {
    // Each half-width holds two courses, so the roof is steep.
    let mut level = y;
    for half in (1_i32..=5).rev() {
        ring(cx, cz, half, |x, z, side| {
            m.put(
                at(x, level, z),
                &stairs("waxed_oxidized_cut_copper", inward(side), false),
            );
        });
        ring(cx, cz, half - 1, |x, z, _| {
            m.put(at(x, level, z), "minecraft:waxed_oxidized_cut_copper");
            m.put(at(x, level + 1, z), "minecraft:waxed_oxidized_cut_copper");
        });
        level += 2;
    }
    m.put(at(cx, level, cz), "minecraft:waxed_copper_block");
    m.put(at(cx, level + 1, cz), "minecraft:waxed_chiseled_copper");
    for dy in 2..5 {
        m.put(
            at(cx, level + dy, cz),
            "minecraft:lightning_rod[facing=up,powered=false,waterlogged=false]",
        );
    }
}

pub fn build(m: &mut Model) -> Result<(), String> {
    let (cx, y, cz) = (TOWER.x, TOWER.y, TOWER.z);
    shaft(m, (cx, y, cz));
    windows(m, (cx, y, cz));
    door(m, (cx, y, cz))?;
    cornice(m, (cx, y + 16, cz), 4, "polished_blackstone_brick");
    clock_stage(m, (cx, y + 17, cz));
    cornice(m, (cx, y + 25, cz), 4, "waxed_cut_copper");
    spire(m, (cx, y + 26, cz));
    m.put(at(cx, y, cz), "minecraft:glowstone");
    Ok(())
}
