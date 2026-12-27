//! Each part of vanilla survival has a switch in `[plugins]`: what a client sees with it off,
//! and a game with all of them off (issue #1526).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::fmt::Write as _;

mod all_off;
mod blocks;
mod players;
mod world;

/// Every ID that turns off a part.
const PARTS: [&str; 18] = [
    "vanilla:mobs",
    "vanilla:redstone",
    "vanilla:growth",
    "vanilla:fire",
    "vanilla:copper",
    "vanilla:crafting",
    "vanilla:hunger",
    "vanilla:daylight",
    "vanilla:sleep",
    "vanilla:advancements",
    "vanilla:statistics",
    "vanilla:recipe-book",
    "vanilla:portals",
    "vanilla:loot",
    "vanilla:fishing",
    "vanilla:hives",
    "vanilla:commands",
    "vanilla:trading",
];

/// The config tables that turn `ids` off. Tables, so that they fit after any other table.
fn off(ids: &[&str]) -> String {
    ids.iter().fold(String::new(), |mut out, id| {
        let _ = writeln!(out, "[plugins.\"{id}\"]\nenabled = false");
        out
    })
}
