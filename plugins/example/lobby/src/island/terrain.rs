//! The floating rock: a disc with a ragged rim that tapers to a point below.

use crate::layout::{DECK, RADIUS};

/// A fixed scramble of a position, so that every run builds the same island.
fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mixed = x
        .cast_unsigned()
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(y.cast_unsigned().wrapping_mul(0x85EB_CA77))
        .wrapping_add(z.cast_unsigned().wrapping_mul(0xC2B2_AE3D));
    (mixed ^ (mixed >> 15)).wrapping_mul(0x2545_F491) >> 8
}

/// Round patches of green between the paving, at most one in each cell of 9 by 9.
fn garden(x: i32, z: i32) -> bool {
    let (dx, dz) = (x.rem_euclid(9) - 4, z.rem_euclid(9) - 4);
    let pick = hash(x.div_euclid(9), 4, z.div_euclid(9));
    pick % 3 == 0 && dx * dx + dz * dz <= 11 + i32::try_from(hash(x, 5, z) % 5).unwrap_or(0)
}

fn surface(x: i32, z: i32, from_edge: i32) -> &'static str {
    if from_edge < 90 {
        "minecraft:stone_bricks"
    } else if garden(x, z) {
        // Patches of green between the paving.
        "minecraft:moss_block"
    } else {
        match hash(x, 0, z) % 9 {
            0 => "minecraft:andesite",
            1 | 2 => "minecraft:cracked_stone_bricks",
            3 => "minecraft:gravel",
            _ => "minecraft:cobblestone",
        }
    }
}

fn rock(x: i32, y: i32, z: i32) -> &'static str {
    match hash(x, y, z) % 40 {
        0 => "minecraft:waxed_weathered_copper",
        1..=8 => "minecraft:andesite",
        9..=16 => "minecraft:tuff",
        _ => "minecraft:stone",
    }
}

/// Calls `put` for every block of the island's column at `x`, `z`.
pub fn column(x: i32, z: i32, mut put: impl FnMut(i32, &'static str)) {
    let d2 = x * x + z * z;
    // The rim is ragged: up to two blocks further out, as a squared distance.
    let reach = RADIUS * RADIUS + i32::try_from(hash(x / 3, 1, z / 3) % 100).unwrap_or(0);
    if d2 > reach {
        return;
    }
    let depth = 2 + 18 * (reach - d2) / reach + i32::try_from(hash(x, 2, z) % 3).unwrap_or(0);
    put(DECK, surface(x, z, reach - d2));
    for y in DECK - depth..DECK {
        let state = if y >= DECK - 2 {
            "minecraft:dirt"
        } else {
            rock(x, y, z)
        };
        put(y, state);
    }
    // A few chains hang from the underside.
    if hash(x, 3, z) % 61 == 0 {
        for y in DECK - depth - 4..DECK - depth {
            put(y, "minecraft:iron_chain[axis=y,waterlogged=false]");
        }
    }
}
