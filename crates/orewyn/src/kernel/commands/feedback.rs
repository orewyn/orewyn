//! What a command says and who hears it: the sender, and for a command that changed
//! something the other operators and the console, as vanilla does
//! ([commands guide](../../../../docs/guides/commands.md#what-operators-hear)).

use crate::model::{PlayerCommand, Span, Style, Text};
use orewyn_shared::world::game_rules::{LOG_ADMIN_COMMANDS, SEND_COMMAND_FEEDBACK};

use super::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Tells the sender why a command did not run. No rule hides this.
    pub(crate) fn reply(&mut self, to: Source, message: &str) {
        if let Some(p) = to.player {
            self.send_command(p, PlayerCommand::Message(Text::plain(message)));
        } else {
            if let Some(answer) = &mut self.console_answer {
                if !answer.is_empty() {
                    answer.push('\n');
                }
                answer.push_str(message);
            }
            tracing::info!(target: "orewyn::console", "{message}");
        }
    }

    /// Whether the sender's world has `send_command_feedback` on.
    pub(crate) fn feedback_on(&mut self, by: Source) -> bool {
        let world = self.world_of_source(by);
        self.rules_of(&world).bool(SEND_COMMAND_FEEDBACK)
    }

    /// Answers a command that only asked something. A player with the rule off hears
    /// nothing; the console and RCON always do.
    pub(crate) fn answer(&mut self, to: Source, message: &str) {
        if to.player.is_none() || self.feedback_on(to) {
            self.reply(to, message);
        }
    }

    /// Answers a command that changed something, and tells the other operators and the
    /// console.
    pub(crate) fn success(&mut self, by: Source, message: &str) {
        self.answer(by, message);
        self.tell_operators(by, message);
    }

    fn tell_operators(&mut self, by: Source, message: &str) {
        let (name, wanted) = match by.player {
            Some(p) => (self.player_name(p), true),
            None if by.rcon => ("Rcon".to_owned(), self.commands.broadcast_rcon),
            None => ("Server".to_owned(), self.commands.broadcast_console),
        };
        if !wanted {
            return;
        }
        // The console has its own answer already.
        let logged = by.player.is_some() || by.rcon;
        let world = self.world_of_source(by);
        if logged && self.rules_of(&world).bool(LOG_ADMIN_COMMANDS) {
            tracing::info!(target: "orewyn::console", "[{name}: {message}]");
        }
        if !self.feedback_on(by) {
            return;
        }
        let operators: Vec<EntityId> = self
            .players
            .values()
            .copied()
            .filter(|p| Some(*p) != by.player && self.level_of(*p) > 0)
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
