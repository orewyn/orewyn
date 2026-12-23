//! The example lobby: a steampunk skyport, written on the SDK and shown off with `loam::kit`.
//! Three plugins in one package.
//!
//! - `example:lobby` runs at world scope: welcome, particles, menus and abilities (`lobby`).
//! - `example:lobby-island` generates the island (`island`).
//! - `example:matches` runs at instance scope: two players at the dock get a match world
//!   (`matches`).
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod island;
mod layout;
mod lobby;
mod matches;

use island::Island;
use lobby::Lobby;
use matches::Matches;

loam::export!(Lobby, Matches, Island);
