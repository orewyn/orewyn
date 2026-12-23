//! The example lobby: a steampunk skyport, written on the SDK and shown off with `orewyn::satchel`.
//! Two plugins in one package.
//!
//! - `example:lobby` runs at world scope: it generates the island (`island`), and does the
//!   welcome, particles, menus and abilities on it (`lobby`).
//! - `example:matches` runs at instance scope: two players at the dock get a match world
//!   (`matches`).
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod island;
mod layout;
mod lobby;
mod matches;

use lobby::Lobby;
use matches::Matches;

orewyn::export!(Lobby, Matches);
