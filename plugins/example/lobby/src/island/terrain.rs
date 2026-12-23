//! The floating rock: a ragged disc that hangs down in crags, the small rocks around it, and
//! the engine that holds it up.

use alloc::string::String;

use loam::kit::geom::BlockPos;
use loam::kit::shapes::{self, Fill};

use super::brush::{CHAIN, HANGING, at, hash, leaves, log, mix};
use super::model::Model;
use crate::layout::{DECK, RADIUS};

/// How far a column of a rock with this radius reaches below its top, or `None` outside it.
fn depth(x: i32, z: i32, radius: i32, deepest: i32) -> Option<i32> {
    let ragged = i32::try_from(hash(x / 3, 1, z / 3) % 90).unwrap_or(0);
    let reach = radius * radius + ragged * radius / 34;
    let d2 = x * x + z * z;
    if d2 > reach {
        return None;
    }
    // Steeper towards the middle, with crags in clumps of three by three.
    let inner = 100 - 100 * d2 / reach;
    let crag = i32::try_from(hash(x.div_euclid(3), 7, z.div_euclid(3)) % 100).unwrap_or(0);
    let spike = if hash(x.div_euclid(2), 9, z.div_euclid(2)) % 23 == 0 {
        deepest / 4
    } else {
        0
    };
    let body = deepest * inner / 100 * (40 + inner * 60 / 100) / 100;
    Some(
        2 + body * (70 + crag * 60 / 100) / 100
            + spike * inner / 100
            + i32::try_from(hash(x, 2, z) % 3).unwrap_or(0),
    )
}

/// The rock's blocks: dirt under the top, then paler stone, then deepslate, with ores.
fn stone(x: i32, y: i32, z: i32, below: i32) -> &'static str {
    let p = at(x, y, z);
    // Strata with a wobble, so the bands are not flat.
    let band = below + i32::try_from(hash(x / 4, 3, z / 4) % 3).unwrap_or(0);
    if hash(x, y, z) % 97 == 0 {
        return mix(
            p,
            &["minecraft:raw_copper_block", "minecraft:amethyst_block"],
        );
    }
    match band {
        ..=2 => mix(
            p,
            &[
                "minecraft:dirt",
                "minecraft:coarse_dirt",
                "minecraft:rooted_dirt",
            ],
        ),
        3..=8 => mix(
            p,
            &["minecraft:stone", "minecraft:stone", "minecraft:andesite"],
        ),
        9..=11 => mix(p, &["minecraft:granite", "minecraft:terracotta"]),
        12..=17 => mix(p, &["minecraft:tuff", "minecraft:tuff", "minecraft:stone"]),
        _ => mix(
            p,
            &[
                "minecraft:deepslate",
                "minecraft:deepslate",
                "minecraft:cobbled_deepslate",
            ],
        ),
    }
}

/// One rock with its top at `top`, centred on `cx`, `cz`.
fn rock(m: &mut Model, (cx, top, cz): (i32, i32, i32), radius: i32, deepest: i32, surface: &str) {
    let span = radius + 2;
    for wx in m.xs(cx - span, cx + span) {
        for wz in m.zs(cz - span, cz + span) {
            let (x, z) = (wx - cx, wz - cz);
            let Some(deep) = depth(x, z, radius, deepest) else {
                continue;
            };
            m.put(at(wx, top, wz), surface);
            for y in top - deep..top {
                m.put(at(wx, y, wz), stone(wx, y, wz, top - y));
            }
            // Things that hang from the underside.
            let under = top - deep - 1;
            match hash(wx, 3, wz) % 37 {
                0 => {
                    let length = 2 + i32::try_from(hash(wx, 8, wz) % 5).unwrap_or(0);
                    for y in under - length + 1..=under {
                        m.put(at(wx, y, wz), CHAIN);
                    }
                    m.put(at(wx, under - length, wz), HANGING);
                }
                1..=4 => m.put(
                    at(wx, under, wz),
                    "minecraft:hanging_roots[waterlogged=false]",
                ),
                _ => {}
            }
        }
    }
}

/// A small rock with a tree on it, moored to the island by a chain.
fn islet(m: &mut Model, x: i32, y: i32, z: i32, radius: i32) {
    rock(
        m,
        (x, y, z),
        radius,
        radius * 2 + 2,
        "minecraft:grass_block[snowy=false]",
    );
    mooring(m, at(x, y, z), at(x * 26 / 45, DECK - 6, z * 26 / 45));
    for dy in 1..=4 {
        m.put(at(x, y + dy, z), &log("spruce", "y"));
    }
    for (dy, r) in [(2, 3), (3, 2), (4, 2), (5, 1), (6, 0)] {
        for dx in -r..=r {
            for dz in -r..=r {
                if dx * dx + dz * dz <= r * r + i32::from(r > 1) {
                    m.add(at(x + dx, y + dy, z + dz), &leaves("spruce"));
                }
            }
        }
    }
}

/// A sagging chain from one rock to another.
fn mooring(m: &mut Model, from: BlockPos, to: BlockPos) {
    let steps = (to.x - from.x).abs().max((to.z - from.z).abs()).max(1);
    for i in 0..=steps {
        let sag = 4 * 5 * i * (steps - i) / (steps * steps);
        let p = at(
            from.x + (to.x - from.x) * i / steps,
            from.y + (to.y - from.y) * i / steps - sag,
            from.z + (to.z - from.z) * i / steps,
        );
        for below in [0, 1] {
            m.add(at(p.x, p.y - below, p.z), CHAIN);
        }
    }
}

/// The levitation engine under the island: a glowing heart in a copper cage.
fn engine(m: &mut Model, y: i32) -> Result<(), String> {
    let heart = at(0, y, 0);
    m.shape(
        shapes::sphere(heart, 3.4, Fill::Solid),
        "minecraft:sea_lantern",
    )?;
    for ring in [0, 1] {
        for (dx, dy, dz) in circle_points(6) {
            let p = if ring == 0 {
                at(dx, y + dy, dz)
            } else {
                at(dz, y + dy, dx)
            };
            m.put(p, "minecraft:waxed_copper_block");
        }
    }
    m.shape(
        shapes::circle(heart, 8.0),
        "minecraft:waxed_exposed_cut_copper",
    )?;
    for d in 6..=8 {
        for p in [at(d, y, 0), at(-d, y, 0), at(0, y, d), at(0, y, -d)] {
            m.put(p, "minecraft:waxed_exposed_cut_copper");
        }
    }
    // Chains up into the rock.
    for (dx, dz) in [(6, 0), (-6, 0), (0, 6), (0, -6)] {
        let mut up = y + 1;
        while up < DECK && m.get(at(dx, up, dz)).is_none_or(|b| b.contains("copper")) {
            m.add(at(dx, up, dz), CHAIN);
            up += 1;
        }
    }
    Ok(())
}

/// The points of an upright ring of radius `r`, as offsets.
fn circle_points(r: i32) -> impl Iterator<Item = (i32, i32, i32)> {
    (-r..=r).flat_map(move |a| {
        (-r..=r).filter_map(move |b| {
            let d = a * a + b * b;
            (d >= r * r - r && d <= r * r + r).then_some((a, b, 0))
        })
    })
}

pub fn build(m: &mut Model) -> Result<(), String> {
    rock(m, (0, DECK, 0), RADIUS, 26, "minecraft:stone_bricks");
    islet(m, 36, DECK - 8, -30, 6);
    islet(m, -34, DECK - 3, -34, 5);
    islet(m, 42, DECK + 4, 22, 4);
    engine(m, DECK - 40)
}
