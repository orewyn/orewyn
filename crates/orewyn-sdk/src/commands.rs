//! Log lines and raised events. Both leave the plugin at the call, so a handler that traps
//! later has still sent them.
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
use crate::world::orewyn::plugin::send;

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
        // A log line is never refused.
        let _ = send::log(level as u8, &message.into());
    }

    /// Writes an info line.
    pub fn info(&mut self, message: impl Into<String>) {
        self.log(Level::Info, message);
    }

    /// Writes a warning.
    pub fn warn(&mut self, message: impl Into<String>) {
        self.log(Level::Warn, message);
    }

    /// Raises an event that the plugin defines, with its own payload bytes. The host
    /// refuses it in a decide handler and writes why to the log.
    pub fn raise(&mut self, event: &str, payload: impl Into<Vec<u8>>) {
        if let Err(why) = send::raise(event, &payload.into()) {
            self.warn(why);
        }
    }
}
