//! A Java Edition client built on the generated codecs, for tests.
//!
//! It speaks the client side of the protocol, so tests observe exactly what
//! a vanilla client would. `orewyn` re-exports it as `orewyn::tools::testclient`.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod behave;
mod blocks;
mod book;
mod bundle;
mod capture;
mod chunks;
mod client;
mod codec;
mod combat;
mod commands;
mod configuration;
mod dialog;
mod effects;
mod entered;
mod entities;
mod error;
mod gestures;
mod interact;
mod inventory;
mod login;
mod map;
mod markup;
mod menu;
mod merchant;
mod message_click;
mod others;
mod packs;
mod placed;
mod play;
mod rcon;
mod seen;
mod seen_scoreboard;
mod shown;
mod signed;
mod spectate;
mod stance;
mod status;
mod stub;
mod time;
mod use_on;
mod vehicle;
mod world;
mod written;

use orewyn_net as net;

/// The paths that the files had inside `orewyn`, kept.
mod tools {
    pub(crate) use crate as testclient;
}

pub use behave::{Pumped, SEND_NAMES};
pub use book::{BookSeen, Recipe};
pub use capture::{Captured, read_capture, write_capture};
pub use chunks::ChunkFormat;
pub use client::{QueryAnswer, TestClient};
pub use codec::check_frame;
pub use combat::Fought;
pub use commands::Sky;
pub use configuration::{Configured, Hello, TagsOfRegistry};
pub use dialog::ShownDialog;
pub use effects::Effected;
pub use entities::ShownEntity;
pub use error::ClientError;
pub use inventory::{Dropped, FIRST_CONTAINER, Screen, Stack};
pub use login::LoginOutcome;
pub use map::MapPicture;
pub use markup::markup;
pub use menu::ShownItem;
pub use others::Other;
pub use packs::PackShown;
pub use play::{Joined, KeptAlive};
pub use rcon::Rcon;
pub use seen::Seen;
pub use seen_scoreboard::SeenScoreboard;
pub use signed::{ChatKind, ChatReceived, PlayerKey, Tamper};
pub use stub::StubSessionService;
pub(crate) use time::{after, left};

/// The protocol crate, so tests can name packets and types without
/// depending on it directly.
pub use orewyn_protocol as protocol;

/// The auth crate, for offline IDs and the key exchange in tests.
pub use orewyn_net::auth;
