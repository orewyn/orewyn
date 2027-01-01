//! What a command says and who hears it: the sender, and for a command that changed
//! something the other operators and the console, as vanilla does
//! ([commands guide](../../../../docs/guides/commands.md#what-operators-hear)).

use crate::model::{PlayerCommand, Span, Style, Text};
use orewyn_contracts::logs::{self, Quote};
use orewyn_shared::world::game_rules::{LOG_ADMIN_COMMANDS, SEND_COMMAND_FEEDBACK};

use super::{Heard, Source};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::permissions::operator::HEAR_COMMANDS;

impl State {
    /// The name that a command speaks under: what runs it, or else who sent it.
    pub(super) fn source_name(&self, by: &Source) -> String {
        match by.executor {
            Some(e) => self.entity_name(e),
            None if by.rcon => "Rcon".to_owned(),
            None => "Server".to_owned(),
        }
    }

    /// What the command that runs answers to `return run`, where it counts something.
    pub(crate) fn result(&mut self, value: impl TryInto<i32>) {
        self.functions.outcome = Some(value.try_into().unwrap_or(i32::MAX));
    }

    /// Tells the sender why a command did not run. No rule hides this.
    pub(crate) fn reply(&mut self, to: &Source, message: &str) {
        self.functions.outcome.get_or_insert(0);
        // A chain that forked fails quietly, as vanilla's does.
        if to.heard != Heard::NoFailures {
            self.say_to(to, message);
        }
    }

    pub(super) fn say_to(&mut self, to: &Source, message: &str) {
        if to.heard == Heard::Nothing {
            // Nobody hears it, but the plugin that ran the line still learns it.
            self.keep_said(message);
            return;
        }
        if let Some(p) = to.player {
            self.keep_said(message);
            self.send_command(p, PlayerCommand::Message(Text::plain(message)));
        } else {
            self.add_answer(message);
            if let Some(line) = logs::quote_plugin(&self.asked.by, Quote::Report, message) {
                tracing::info!(target: "orewyn::console", "{line}");
            }
        }
    }

    /// Adds a line to the answer that a console waits for.
    pub(super) fn add_answer(&mut self, message: &str) {
        self.keep_said(message);
        if let Some(answer) = &mut self.consoles.answer {
            if !answer.is_empty() {
                answer.push('\n');
            }
            answer.push_str(message);
        }
    }

    fn keep_said(&mut self, message: &str) {
        if let Some(said) = &mut self.asked.said {
            message.clone_into(said);
        }
    }

    /// Whether the sender's world has `send_command_feedback` on.
    pub(crate) fn feedback_on(&mut self, by: &Source) -> bool {
        self.rules_of(&by.world).bool(SEND_COMMAND_FEEDBACK)
    }

    /// Answers a command that only asked something. A player with the rule off hears
    /// nothing; the console and RCON always do.
    pub(crate) fn answer(&mut self, to: &Source, message: &str) {
        self.functions.outcome.get_or_insert(1);
        if to.player.is_none() || self.feedback_on(to) {
            self.say_to(to, message);
        }
    }

    /// Answers a command that changed something, and tells the other operators and the
    /// console.
    pub(crate) fn success(&mut self, by: &Source, message: &str) {
        self.answer(by, message);
        self.tell_operators(by, message, None);
    }

    /// The log names the plugin whose command it was.
    pub(super) fn tell_operators(&mut self, by: &Source, message: &str, plugin: Option<&str>) {
        let wanted = match by.player {
            Some(_) => true,
            None if by.rcon => self.commands.broadcast_rcon,
            None => self.commands.broadcast_console,
        };
        if !wanted || by.heard == Heard::Nothing {
            return;
        }
        // The console has its own answer already.
        let logged = by.player.is_some() || by.rcon;
        let name = self.source_name(by);
        if logged && self.rules_of(&by.world).bool(LOG_ADMIN_COMMANDS) {
            // The text of a plugin's command is cut and limited, also of a built-in command
            // that a plugin runs.
            let from = plugin.unwrap_or(&self.asked.by);
            if let Some(line) = logs::quote_plugin(from, Quote::Report, message) {
                tracing::info!(target: "orewyn::console", { plugin.id = plugin }, "[{name}: {line}]");
            }
        }
        if !self.feedback_on(by) {
            return;
        }
        let operators: Vec<EntityId> = self
            .players
            .values()
            .copied()
            .filter(|p| Some(*p) != by.player && self.player_may(*p, HEAR_COMMANDS))
            .collect();
        let line = Text {
            spans: vec![Span {
                text: format!("[{name}: {message}]"),
                color: Some("gray".to_owned()),
                style: Style(Style::ITALIC),
                ..Span::default()
            }],
        };
        for p in operators {
            self.send_command(p, PlayerCommand::Message(line.clone()));
        }
    }
}
