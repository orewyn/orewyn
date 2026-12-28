//! What a plugin says to a command of standard input or RCON
//! (`host:display/write` `answer-console` and `command-result`). Any plugin can name any
//! number, so only the plugin of the command reaches it.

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
}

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
        }
    }
}
