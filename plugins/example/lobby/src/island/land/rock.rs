//! What the land is made of: rock in level strata, and the ground cover on top of it.

use super::super::brush::{at, hash, mix};
use super::shape::noise;

/// The rock at a position, in bands that run level through every cliff.
pub fn stratum(x: i32, y: i32, z: i32) -> &'static str {
    let p = at(x, y, z);
    if hash(x, y, z) % 131 == 0 {
        return mix(
            p,
            &["minecraft:raw_copper_block", "minecraft:amethyst_block"],
        );
    }
    let wavy = y + noise(x, z, 17, 7) * 4 / 256;
    let choices: &[&str] = match wavy {
        ..=82 => &[
            "minecraft:deepslate",
            "minecraft:deepslate",
            "minecraft:cobbled_deepslate",
        ],
        83..=90 => &["minecraft:tuff", "minecraft:tuff", "minecraft:deepslate"],
        91..=103 => &["minecraft:stone", "minecraft:stone", "minecraft:andesite"],
        104..=106 => &["minecraft:granite", "minecraft:terracotta"],
        107..=112 => &[
            "minecraft:stone",
            "minecraft:andesite",
            "minecraft:andesite",
        ],
        113..=115 => &[
            "minecraft:calcite",
            "minecraft:calcite",
            "minecraft:diorite",
        ],
        116..=122 => &[
            "minecraft:stone",
            "minecraft:stone",
            "minecraft:cobblestone",
        ],
        123..=125 => &["minecraft:brown_terracotta", "minecraft:granite"],
        126..=131 => &["minecraft:andesite", "minecraft:tuff"],
        132..=134 => &["minecraft:light_gray_terracotta", "minecraft:diorite"],
        135..=139 => &["minecraft:stone", "minecraft:andesite"],
        140..=142 => &["minecraft:tuff", "minecraft:deepslate"],
        143..=148 => &["minecraft:stone", "minecraft:stone", "minecraft:andesite"],
        149..=151 => &["minecraft:calcite", "minecraft:diorite"],
        _ => &["minecraft:stone", "minecraft:diorite", "minecraft:andesite"],
    };
    mix(p, choices)
}

/// The top block of a column whose lowest neighbour is `drop` blocks below it, and whether
/// plants grow there.
pub fn cover(x: i32, y: i32, z: i32, drop: i32) -> (&'static str, bool) {
    let p = at(x, y, z);
    let line = 150 + noise(x, z, 7, 8) * 7 / 256;
    if y >= line {
        return ("minecraft:snow_block", false);
    }
    if drop >= 3 {
        return (stratum(x, y, z), false);
    }
    if y >= line - 8 {
        let scree = [
            "minecraft:gravel",
            "minecraft:stone",
            "minecraft:snow_block",
        ];
        return (mix(p, &scree), false);
    }
    match noise(x, z, 6, 9) {
        ..=60 => ("minecraft:coarse_dirt", false),
        61..=190 => ("minecraft:grass_block[snowy=false]", true),
        _ => ("minecraft:moss_block", true),
    }
}

/// What stands on grass, if anything.
pub fn plant(x: i32, z: i32) -> Option<&'static str> {
    match hash(x, 11, z) % 40 {
        0..=6 => Some("minecraft:short_grass"),
        7 | 8 => Some("minecraft:fern"),
        9 => Some("minecraft:poppy"),
        10 => Some("minecraft:oxeye_daisy"),
        11 => Some("minecraft:cornflower"),
        _ => None,
    }
}
