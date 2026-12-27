//! What a plugin says that its command changed (`host:display/write` `command-success`): the
//! sender, the other operators and the log hear it as for a built-in command
//! ([ADR-0599](../../../../docs/adr/ADR-0599-a-plugin-reports-what-its-command-changed.md)).

use orewyn_contracts::logs::{self, Quote};
use uuid::Uuid;

use super::{Heard, Said, Source};
use crate::kernel::tick::State;
use crate::kernel::{Sender, Worlds, worlds::Op};
use crate::model::{PlayerCommand, Text};

/// A command of a plugin that changed something.
#[derive(Debug, Clone, PartialEq)]
pub struct Success {
    /// Whose command it is.
    pub plugin: String,
    /// The player who sent the line.
    pub sender: Option<Uuid>,
    /// What `@s` means, whose name the operators see.
    pub executor: Option<Uuid>,
    /// The world whose game rules apply.
    pub world: String,
    /// Who hears what the command says.
    pub heard: Heard,
    /// The waiting command that this is part of, or 0.
    pub console: u32,
    /// What it changed.
    pub text: Text,
}

impl Worlds {
    /// Queues what a command of a plugin changed.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn command_success(&self, by: &Sender<'_>, report: Success) -> Result<(), String> {
        self.push(by, Op::CommandSuccess(Box::new(report)))
    }
}

impl State {
    pub(super) fn report_success(&mut self, report: Success) {
        if report.heard == Heard::Nothing {
            return;
        }
        let world = if self.worlds.list().contains(&report.world) {
            report.world
        } else {
            self.worlds.default_world().to_owned()
        };
        let by = Source {
            player: report.sender.and_then(|p| self.players.get(&p).copied()),
            executor: report.executor.and_then(|e| self.entity_with_id(e)),
            rcon: self.consoles.rcon(report.console, &report.plugin),
            world,
            heard: report.heard,
            ..self.source(None)
        };
        // One line in the log and in the chat, whatever the plugin wrote.
        let plain = report.text.to_plain().replace(char::is_control, " ");
        match by.player {
            Some(player) if self.feedback_on(&by) => {
                self.send_command(player, PlayerCommand::Message(report.text));
            }
            Some(_) => {}
            // The sender left, so nobody takes the answer.
            None if report.sender.is_some() => {}
            None if report.console != 0 => {
                self.plugin_said(&report.plugin, report.console, Said::Text(plain.clone()));
            }
            // As `say_to`, with the log line cut and limited.
            None => {
                self.add_answer(&plain);
                if let Some(line) = logs::quote(&report.plugin, Quote::Report, &plain) {
                    tracing::info!(target: "orewyn::console", "{line}");
                }
            }
        }
        self.tell_operators(&by, &plain, Some(&report.plugin));
    }
}
