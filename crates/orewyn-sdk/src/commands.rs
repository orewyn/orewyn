//! The command buffer: log lines and raised events.
//!
//! The host runs the buffer after the call. A call that traps loses it.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn handler(ctx: &mut Ctx) {
//!     ctx.info("started");
//!     ctx.raise("acme:shop/opened", b"payload");
//! }
//! # let _ = handler;
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use crate::ctx::Ctx;
use crate::world::orewyn::plugin::types as t;

/// The level of a log line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Level {
    /// Finest detail.
    Trace = 0,
    /// Detail for debugging.
    Debug = 1,
    /// Normal news.
    Info = 2,
    /// Something is wrong, but the plugin goes on.
    Warn = 3,
    /// Something failed.
    Error = 4,
}

impl Ctx {
    /// Writes a line to the instance log. The manifest needs `host:log/write`.
    pub fn log(&mut self, level: Level, message: impl Into<String>) {
        self.commands.push(t::Command::Log(t::LogLine {
            level: level as u8,
            message: message.into(),
        }));
    }

    /// Writes an info line.
    pub fn info(&mut self, message: impl Into<String>) {
        self.log(Level::Info, message);
    }

    /// Writes a warning.
    pub fn warn(&mut self, message: impl Into<String>) {
        self.log(Level::Warn, message);
    }

    /// Raises an event that the plugin defines, with its own payload bytes.
    pub fn raise(&mut self, event: &str, payload: impl Into<Vec<u8>>) {
        self.commands.push(t::Command::Raise(t::RaiseEvent {
            event: event.into(),
            payload: payload.into(),
        }));
    }
}
