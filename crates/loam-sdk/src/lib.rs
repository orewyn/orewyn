//! Preview: this API changes before 0.7.3.
//!
//! The Rust SDK for Loam plugins. A plugin is a WebAssembly component; this
//! crate is the thin, typed layer between your code and the bindings of the
//! host's WIT. It adds no behaviour that the host does not have: every call
//! goes through the host.
//!
//! Plugin code is `no_std`: a plugin has no clock, no threads and no sockets,
//! and the SDK offers no API for them. Use the [`prelude`], which brings
//! `String`, `Vec`, `format!` and `vec!` from `alloc`.
//!
//! | Module | What it wraps |
//! |---|---|
//! | [`plugin`] | The plugin type, start, scope context |
//! | [`events`] | Typed events and decision builders |
//! | [`contracts`] | Typed calls to contracts |
//! | [`components`] | Typed slices over query columns, write columns |
//! | [`cmd`] | Commands: `#[loam::command]`, typed arguments, replies |
//! | [`commands`] | The command buffer: log, raise |
//! | [`messages`] | The host message bus |
//! | [`menus`] | Chest screens with named items |
//! | [`hooks`] | Save, restore, merge and split hooks |
//! | [`random`] | The seeded generator |
//! | [`text`] | Text components, the `text!` macro, `mini`, `legacy`, `gradient` |
//! | [`kit`] | Pure helpers: shapes, particle patterns, text to blocks, cooldowns ([`loam-kit`](kit)) |
//!
//! ```
//! use loam::prelude::*;
//!
//! #[derive(Default)]
//! struct Greeter {
//!     pings: u32,
//! }
//!
//! impl Plugin for Greeter {
//!     const ID: &'static str = "acme:greeter";
//! }
//!
//! impl Greeter {
//!     fn ping(&mut self, _ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
//!         self.pings += 1;
//!         Decisions::new().set_motd(text!("Ping number {}", self.pings))
//!     }
//! }
//! # let mut g = Greeter::default();
//! # let _ = &mut g;
//! ```
#![no_std]
#![deny(unsafe_code)]
#![deny(missing_docs)]

extern crate alloc;

pub mod blocks;
pub mod clients;
pub mod cmd;
pub mod commands;
pub mod components;
pub mod contracts;
mod ctx;
pub mod display;
mod error;
pub mod events;
mod export;
pub mod handles;
pub mod hooks;
pub mod manifest;
pub mod menus;
pub mod messages;
pub mod plugin;
pub mod random;
pub mod rt;
mod scope;
pub mod settings;
pub mod text;
#[doc(hidden)]
#[allow(unsafe_code, reason = "the bindings of a plugin with its own WIT")]
pub mod world;

pub use ctx::{Ctx, Query};
pub use error::Error;
/// Pure helpers that never call the host: shapes and more. See the [kit guide](https://github.com/ImTomEddy/loam/blob/main/docs/guides/sdk/kit.md).
pub use loam_kit as kit;
pub use loam_sdk_macros::{command, contract, handlers, plugin, provides};
/// The chunk model and the bytes that the world contracts carry (`loam-world`), for a plugin
/// that implements `loam:world-gen/api`. See the [generators guide](https://github.com/ImTomEddy/loam/blob/main/docs/guides/sdk/generators.md).
pub use loam_world as chunks;
pub use scope::Scope;

/// What the macros expand to. Not for plugin code.
#[doc(hidden)]
pub mod __private {
    pub use alloc::boxed::Box;
    pub use alloc::format;
    pub use alloc::string::String;
    pub use alloc::vec::Vec;
}

/// One import for plugin code: `use loam::prelude::*;`.
pub mod prelude {
    pub use alloc::borrow::ToOwned;
    pub use alloc::boxed::Box;
    pub use alloc::format;
    pub use alloc::string::{String, ToString};
    pub use alloc::vec;
    pub use alloc::vec::Vec;

    pub use crate::blocks::{BiomeId, BlockState, HeightKind};
    pub use crate::clients::{Abilities, ClientInfo, GameMode};
    pub use crate::cmd::Command;
    pub use crate::commands::Level;
    pub use crate::components::{Row, Rows};
    pub use crate::display::{BarColor, Team};
    pub use crate::events::{
        BlockFace, Cancellable, Decisions, DigStage, Hand, Kind, Modifier, PlayerChat,
        PlayerCommand, PlayerDig, PlayerHeldSlot, PlayerJoin, PlayerLogin, PlayerMenuClick,
        PlayerMenuClosed, PlayerMove, PlayerPayload, PlayerPong, PlayerSwing, PlayerUseItem,
        PlayerUseOnBlock, Reaction, SampleEntry, StatusPing, StatusView, Step, Value, WorldEvent,
        WorldEventKind,
    };
    pub use crate::handles::{PlayerHandle, WorldHandle};
    pub use crate::hooks::{RegionHooks, StateEntry, StateHooks, StateKey};
    pub use crate::menus::{Menu, MenuItem};
    pub use crate::messages::Message;
    pub use crate::plugin::{Handlers, Plugin};
    pub use crate::random::Random;
    pub use crate::text::{Span, Text};
    pub use crate::{Ctx, Error, Query, Scope, text};
}

/// The Rust blocks of the SDK guides are compiled as doctests, so they cannot go stale.
#[cfg(doctest)]
mod guides {
    macro_rules! guide {
        ($name:ident, $file:literal) => {
            #[doc = include_str!(concat!("../../../docs/guides/sdk/", $file))]
            struct $name;
        };
    }
    guide!(GettingStarted, "getting-started.md");
    guide!(Concepts, "concepts.md");
    guide!(Events, "events.md");
    guide!(Contracts, "contracts.md");
    guide!(Data, "data.md");
    guide!(Scopes, "scopes.md");
    guide!(Reload, "reload.md");
    guide!(Testing, "testing.md");
    guide!(Limits, "limits.md");
    guide!(Kit, "kit.md");
    guide!(Generators, "generators.md");
}
