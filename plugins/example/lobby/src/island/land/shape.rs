//! The shape of the land: its ragged outline, the terraces that step down from the deck, and
//! the mountain behind it. All integer arithmetic, so that every run builds the same island.

use super::super::brush::hash;
use crate::layout::{DECK, RADIUS};

/// Smooth noise from 0 to 255, with features `scale` blocks across.
pub fn noise(x: i32, z: i32, scale: i32, seed: i32) -> i32 {
    let (cx, cz) = (x.div_euclid(scale), z.div_euclid(scale));
    let smooth = |t: i32| t * t * (3 * 256 - 2 * t) / (256 * 256);
    let tx = smooth(x.rem_euclid(scale) * 256 / scale);
    let tz = smooth(z.rem_euclid(scale) * 256 / scale);
    let corner = |dx, dz| i32::try_from(hash(cx + dx, seed, cz + dz) % 256).unwrap_or(0);
    let near = corner(0, 0) * (256 - tx) + corner(1, 0) * tx;
    let far = corner(0, 1) * (256 - tx) + corner(1, 1) * tx;
    (near * (256 - tz) + far * tz) / (256 * 256)
}

/// The parts of the island's outline: centre and half widths.
const LOBES: [[i32; 4]; 5] = [
    [0, 0, 39, 39],
    [-4, -66, 66, 48],
    [38, 2, 28, 24],
    [-24, 24, 20, 18],
    [42, -38, 24, 26],
];

/// How many blocks a column is inside the outline; zero or less is open air.
pub fn inland(x: i32, z: i32) -> i32 {
    let ragged = (noise(x, z, 9, 1) - 128) / 22 + (noise(x, z, 4, 2) - 128) / 64;
    let lobes = LOBES.iter().map(|[cx, cz, a, b]| {
        let (dx, dz) = ((x - cx) * 100 / a, (z - cz) * 100 / b);
        (100 - (dx * dx + dz * dz).isqrt()) * a.min(b) / 100
    });
    let edge = lobes.max().unwrap_or(0) + ragged;
    // The airship moors to the west and the billboard floats to the south.
    let airship = x < -33 && z.abs() < 15;
    if airship || z > 41 { 0 } else { edge }
}

/// The mountain's peaks: position, height above the deck and radius.
const PEAKS: [[i32; 4]; 5] = [
    [-20, -74, 72, 50],
    [26, -82, 54, 40],
    [48, -44, 28, 26],
    [-48, -56, 32, 30],
    [2, -60, 34, 34],
];

/// The mountain's height above the deck before it is cut into layers.
fn mountain(x: i32, z: i32) -> i32 {
    let peak = PEAKS.iter().map(|[cx, cz, height, radius]| {
        let d = ((x - cx) * (x - cx) + (z - cz) * (z - cz)).isqrt();
        let s = (radius - d).max(0) * 256 / radius;
        // Concave slopes: steep near the top, gentle at the foot.
        height * (s * (128 + s / 2) / 256) / 256
    });
    let crags = (noise(x, z, 11, 3) - 128) / 20 + (noise(x, z, 5, 4) - 128) / 50;
    // The mountain fades out towards the buildings.
    let fade = (-z - 32).clamp(0, 14);
    let raw = peak.max().unwrap_or(0);
    if raw == 0 {
        0
    } else {
        (raw + crags).max(0) * fade / 14
    }
}

/// Cuts a height into layers: a wide ledge, then a cliff up to the next one.
fn terraced(height: i32) -> i32 {
    const STEP: i32 = 7;
    let (layer, rest) = (height / STEP, height % STEP);
    layer * STEP + (rest - 4).max(0) * STEP / 3
}

/// The y of the ground's top block, where there is ground.
pub fn top(x: i32, z: i32) -> i32 {
    let out = (x * x + z * z).isqrt();
    if out <= RADIUS {
        return DECK;
    }
    // Ledges step down away from the deck.
    let wobble = (noise(x, z, 13, 5) - 128) / 40;
    let ledge = DECK - 3 * ((out - RADIUS + wobble).max(0) / 8).min(3);
    let peak = terraced(mountain(x, z));
    if peak > 0 {
        ledge.max(DECK + peak)
    } else {
        ledge
    }
}

/// The y of the lowest block of a column that is `inland` blocks from the edge.
pub fn bottom(x: i32, z: i32, inland: i32) -> i32 {
    let crag = noise(x, z, 5, 6) * 7 / 256 + i32::try_from(hash(x, 2, z) % 3).unwrap_or(0);
    let spike = if hash(x.div_euclid(2), 9, z.div_euclid(2)) % 29 == 0 {
        inland.min(9)
    } else {
        0
    };
    DECK - 9 - (inland * 3 / 4).min(19) - crag - spike + (8 - inland.min(8))
}
