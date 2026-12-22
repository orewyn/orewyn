//! The example lobby: a steampunk skyport, written on the SDK and shown off with `loam::kit`.
//! Two plugins in one package, and the
//! island generator in `plugins/example/skyport`.
//!
//! - `example:lobby` runs at world scope: welcome, particles, menus and abilities (`lobby`).
//! - `example:matches` runs at instance scope: two players at the dock get a match world
//!   (`matches`).
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

// The generator builds where the lobby plays, so both read the same constants.
#[path = "../../skyport/src/layout.rs"]
#[allow(dead_code, reason = "some places only the generator builds")]
mod layout;
mod lobby;
mod matches;

use lobby::Lobby;
use matches::Matches;

loam::export!(Lobby, Matches);
