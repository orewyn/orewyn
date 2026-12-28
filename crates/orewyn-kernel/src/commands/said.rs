//! What a plugin says to a command of standard input or RCON
//! (`host:display/write` `answer-console` and `command-result`). Any plugin can name any
//! number, so only the plugin of the command reaches it.

use super::console::{Consoles, Waiting};
use crate::kernel::tick::State;
use crate::kernel::{Sender, Worlds, worlds::Op};
use orewyn_contracts::logs::{self, Quote};

/// What a plugin says to a command.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Said {
    /// Plain text.
    Text(String),
    /// Its result, 0 if it failed.
    Result(i32),
    /// The command waits for an answer of a later tick.
    Wait,
    /// The command that waits has its answer.
    Done,
}

/// The most ticks that a command waits, 5 seconds at 20 ticks a second: RCON gives up after 10.
const MAX_WAIT: u64 = 100;

impl Worlds {
    /// Says something to the command of the console or RCON with this number.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn console_answer(
        &self,
        by: &Sender<'_>,
        console: u32,
        text: String,
    ) -> Result<(), String> {
        self.say_to_command(by, console, Said::Text(text))
    }

    /// Gives the plugin command `console` its result.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn command_result(&self, by: &Sender<'_>, console: u32, value: i32) -> Result<(), String> {
        self.say_to_command(by, console, Said::Result(value))
    }

    /// Keeps the plugin command `console` open for an answer of a later tick.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn command_wait(&self, by: &Sender<'_>, console: u32) -> Result<(), String> {
        self.say_to_command(by, console, Said::Wait)
    }

    /// Ends the plugin command `console` that waits.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn command_done(&self, by: &Sender<'_>, console: u32) -> Result<(), String> {
        self.say_to_command(by, console, Said::Done)
    }

    fn say_to_command(&self, by: &Sender<'_>, console: u32, said: Said) -> Result<(), String> {
        let plugin = by.plugin.to_owned();
        self.push(
            by,
            Op::Console {
                plugin,
                console,
                said,
            },
        )
    }
}

impl State {
    /// Takes what `plugin` says to the command `console`; the log gets its text in any case.
    pub(super) fn plugin_said(&mut self, plugin: &str, console: u32, said: Said) {
        match said {
            Said::Text(text) => {
                if let Some(line) = logs::quote(plugin, Quote::Report, &text) {
                    tracing::info!(target: "orewyn::console", "{line}");
                }
                self.consoles.add(console, plugin, &text);
            }
            Said::Result(value) => self.consoles.set_result(console, plugin, value),
            Said::Wait => self
                .consoles
                .wait(console, plugin, Some(self.tick + MAX_WAIT)),
            Said::Done => self.consoles.wait(console, plugin, None),
        }
    }
}

impl Consoles {
    /// The command `console` of `plugin`, which alone says something to it.
    fn of(&mut self, console: u32, plugin: &str) -> Option<&mut Waiting> {
        self.waiting.iter_mut().find(|w| w.is(console, plugin))
    }

    /// Adds text that the command `console` of `plugin` said; the log has it already.
    pub(super) fn add(&mut self, console: u32, plugin: &str, text: &str) {
        if let Some(waiting) = self.of(console, plugin) {
            waiting.say(text);
        }
    }

    /// Keeps the result that `plugin` gives its command `console`.
    fn set_result(&mut self, console: u32, plugin: &str, value: i32) {
        if let Some(waiting) = self.of(console, plugin) {
            waiting.result = Some(value);
        }
    }

    /// Until which tick the command `console` of `plugin` waits, if it does.
    fn wait(&mut self, console: u32, plugin: &str, until: Option<u64>) {
        if let Some(waiting) = self.of(console, plugin) {
            waiting.until = until;
        }
    }
}
