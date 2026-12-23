//! The ground level: the compass rose, the streets, the wall around the edge with its lamps,
//! and the things players click.

use alloc::string::String;

use orewyn::satchel::geom::BlockPos;

use super::brush::{at, lamp_post, mix, slab, stairs};
use super::model::Model;
use crate::layout::{BELL, BOARD, BOARDING_LAMP, DECK, RADIUS};

/// Whether a column is on one of the four streets, and how far from its middle line.
fn street(x: i32, z: i32) -> Option<i32> {
    [(x, z), (z, x)]
        .iter()
        .filter(|(across, _)| across.abs() <= 3)
        .map(|(across, _)| across.abs())
        .min()
}

/// The compass rose: rings of copper and stone with four long points.
fn rose(x: i32, z: i32) -> &'static str {
    let d2 = x * x + z * z;
    let (ax, az) = (x.abs(), z.abs());
    let point = ax.min(az) * 3 <= 9 - ax.max(az);
    let diagonal = ax == az && ax <= 5;
    if d2 <= 2 {
        "minecraft:waxed_chiseled_copper"
    } else if point {
        "minecraft:waxed_cut_copper"
    } else if diagonal {
        "minecraft:polished_blackstone"
    } else if d2 <= 56 {
        "minecraft:calcite"
    } else if d2 <= 72 {
        "minecraft:waxed_weathered_cut_copper"
    } else if d2 <= 90 {
        "minecraft:polished_deepslate"
    } else {
        "minecraft:waxed_cut_copper"
    }
}

fn paving(p: BlockPos) -> &'static str {
    let (x, z) = (p.x, p.z);
    let d2 = x * x + z * z;
    if d2 <= 105 {
        return rose(x, z);
    }
    if let Some(across) = street(x, z) {
        return match across {
            3 => "minecraft:polished_deepslate",
            0 if (x + z).rem_euclid(4) == 0 => "minecraft:waxed_cut_copper",
            _ => mix(
                p,
                &["minecraft:stone_bricks", "minecraft:polished_andesite"],
            ),
        };
    }
    let rim = (RADIUS - 4) * (RADIUS - 4);
    if d2 > rim {
        mix(
            p,
            &[
                "minecraft:deepslate_tiles",
                "minecraft:deepslate_tiles",
                "minecraft:cracked_deepslate_tiles",
            ],
        )
    } else if (196..=240).contains(&d2) {
        "minecraft:bricks"
    } else if d2 < 196 {
        mix(
            p,
            &[
                "minecraft:polished_andesite",
                "minecraft:polished_andesite",
                "minecraft:andesite",
                "minecraft:stone_bricks",
            ],
        )
    } else if lawn(x, z) {
        mix(
            p,
            &[
                "minecraft:moss_block",
                "minecraft:moss_block",
                "minecraft:grass_block[snowy=false]",
            ],
        )
    } else {
        mix(
            p,
            &[
                "minecraft:stone_bricks",
                "minecraft:stone_bricks",
                "minecraft:cracked_stone_bricks",
                "minecraft:mossy_stone_bricks",
            ],
        )
    }
}

/// Round lawns between the buildings.
fn lawn(x: i32, z: i32) -> bool {
    [
        (-13, -16),
        (-23, -13),
        (-12, -28),
        (17, 25),
        (-17, 24),
        (-24, 13),
        (27, -6),
        (-18, -23),
        (18, 24),
        (-22, 21),
        (27, 16),
    ]
    .iter()
    .any(|(cx, cz)| (x - cx) * (x - cx) + (z - cz) * (z - cz) <= 26)
}

/// The wall around the edge, with an opening to the dock, and lamps along it.
fn rim(m: &mut Model) {
    let span = RADIUS + 2;
    let inside = |x: i32, z: i32| m_inside(x, z);
    // One further than the kept columns: the lip juts out from the wall.
    let near = |r: core::ops::RangeInclusive<i32>| r.start() - 1..=r.end() + 1;
    for x in near(m.xs(-span, span)) {
        for z in near(m.zs(-span, span)) {
            if !inside(x, z) {
                continue;
            }
            let edge =
                !(inside(x + 1, z) && inside(x - 1, z) && inside(x, z + 1) && inside(x, z - 1));
            // Openings to the dock, the mountain path and the eastern ledges.
            let gate = (x < -26 || x > 26) && z.abs() <= 3 || z < -26 && x.abs() <= 3;
            if !edge || gate {
                continue;
            }
            m.put(at(x, DECK + 1, z), "minecraft:stone_brick_wall");
            // A lip that juts out under the wall.
            let (out_x, out_z, facing) = if x.abs() > z.abs() {
                (x.signum(), 0, if x > 0 { "west" } else { "east" })
            } else {
                (0, z.signum(), if z > 0 { "north" } else { "south" })
            };
            m.put(
                at(x + out_x, DECK, z + out_z),
                &stairs("polished_blackstone_brick", facing, true),
            );
            m.put(at(x, DECK, z), "minecraft:polished_blackstone_bricks");
        }
    }
}

fn m_inside(x: i32, z: i32) -> bool {
    x * x + z * z <= RADIUS * RADIUS
}

fn fixtures(m: &mut Model) {
    m.put(
        BOARD,
        "minecraft:lectern[facing=north,has_book=false,powered=false]",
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
    for x in m.xs(-RADIUS, RADIUS) {
        for z in m.zs(-RADIUS, RADIUS) {
            if m_inside(x, z) {
                m.put(at(x, DECK, z), paving(at(x, DECK, z)));
            }
        }
    }
    // The light in the middle of the plaza also tells the lobby that the island is there.
    m.put(at(0, DECK, 0), "minecraft:glowstone");
    rim(m);
    for (x, z) in [(5, -12), (-5, -12)] {
        lamp_post(m, x, DECK + 1, z, true);
    }
    for (x, z) in [
        (13, -5),
        (13, 5),
        (-13, -5),
        (-13, 5),
        (24, -5),
        (24, 5),
        (-23, -5),
        (-23, 5),
    ] {
        lamp_post(m, x, DECK + 1, z, false);
    }
    // Planters between the plaza and the streets.
    for (sx, sz) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
        for (dx, dz) in [(8, 5), (7, 6), (6, 7), (5, 8)] {
            m.put(
                at(sx * dx, DECK + 1, sz * dz),
                &slab("polished_blackstone", false),
            );
        }
    }
    fixtures(m);
    Ok(())
}
