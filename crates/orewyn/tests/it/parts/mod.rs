//! Each part of vanilla survival has a switch in `[plugins]`: what a client sees with it off,
//! and a game with all of them off (issue #1526).

use std::fmt::Write as _;

mod all_off;
mod blocks;
mod players;
mod world;

/// Every ID that turns off a part.
const PARTS: [&str; 13] = [
    "vanilla:redstone",
    "vanilla:growth",
    "vanilla:copper",
    "vanilla:hunger",
    "vanilla:daylight",
    "vanilla:sleep",
    "vanilla:advancements",
    "vanilla:statistics",
    "vanilla:recipe-book",
    "vanilla:portals",
    "vanilla:loot",
    "vanilla:fishing",
    "vanilla:commands",
];

/// The config tables that turn `ids` off. Tables, so that they fit after any other table.
fn off(ids: &[&str]) -> String {
    ids.iter().fold(String::new(), |mut out, id| {
        let _ = writeln!(out, "[plugins.\"{id}\"]\nenabled = false");
        out
    })
}
