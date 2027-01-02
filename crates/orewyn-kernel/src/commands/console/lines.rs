//! What the waiting command behind a line that a plugin runs gives that line.

use super::{Asked, Consoles};

impl Consoles {
    /// The levels of the command that `ask` is part of, if it waits: only its plugin runs lines
    /// at them, and only for its sender.
    pub(in super::super) fn level(&self, ask: &Asked) -> Option<(u8, Option<u8>)> {
        let mut waiting = self.waiting.iter();
        let found = waiting.find(|w| w.is(ask.console, &ask.plugin) && w.owner.1 == ask.sender);
        found.map(|w| w.level)
    }

    /// Whether a function runs a command of the plugin of `ask` for its sender, whose own
    /// level is `own`: the command has a higher one that nothing gave.
    pub(in super::super) fn in_function(&self, ask: &Asked, own: u8) -> bool {
        self.waiting.iter().any(|w| {
            let same = w.owner.0.as_deref() == Some(&ask.plugin) && w.owner.1 == ask.sender;
            same && w.level.0 > own && w.level.1.is_none()
        })
    }

    /// Whether the command `console` of `plugin` came over RCON.
    pub(in super::super) fn rcon(&self, console: u32, plugin: &str) -> bool {
        self.waiting.iter().any(|w| w.is(console, plugin) && w.rcon)
    }
}
