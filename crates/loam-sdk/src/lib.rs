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
//! | [`commands`] | The command buffer: log, raise |
//! | [`messages`] | The host message bus |
//! | [`hooks`] | Save, restore, merge and split hooks |
//! | [`random`] | The seeded generator |
//! | [`text`] | Text components and the `text!` macro |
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
#![forbid(unsafe_code)]
#![deny(missing_docs)]

extern crate alloc;

pub mod commands;
pub mod components;
pub mod contracts;
mod ctx;
mod error;
pub mod events;
mod export;
pub mod handles;
pub mod hooks;
pub mod manifest;
pub mod messages;
pub mod plugin;
pub mod random;
pub mod rt;
mod scope;
pub mod text;
#[doc(hidden)]
pub mod world;

pub use ctx::{Ctx, Query};
pub use error::Error;
pub use loam_sdk_macros::{contract, handlers, plugin, provides};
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

    pub use crate::commands::Level;
    pub use crate::components::{Row, Rows};
    pub use crate::events::{
        Decisions, Kind, Modifier, PlayerJoin, PlayerLogin, Reaction, SampleEntry, StatusPing,
        StatusView, Step, Value, WorldEvent, WorldEventKind,
    };
    pub use crate::handles::{PlayerHandle, WorldHandle};
    pub use crate::hooks::{RegionHooks, StateEntry, StateHooks, StateKey};
    pub use crate::messages::Message;
    pub use crate::plugin::{Handlers, Plugin};
    pub use crate::random::Random;
    pub use crate::text::{Span, Text};
    pub use crate::{Ctx, Error, Query, Scope, text};
}
