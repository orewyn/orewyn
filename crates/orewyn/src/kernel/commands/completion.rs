//! Completions of what a player types, also those that only the instance or the plugin
//! of the command knows
//! ([ADR-0372](../../../../docs/adr/ADR-0372-command-values-and-suggestions.md)).

use std::collections::{BTreeMap, BTreeSet};

use crate::model::command::{self, Completing, Invocation, Suggestions};
use crate::model::{ClientAction, CommandSuggest, PlayerCommand};

use crate::kernel::split::{Part, Split};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::Op;

/// The most completions that a plugin adds to one request.
const MAX_WORDS: usize = 100;
/// The longest completion.
const MAX_LENGTH: usize = 256;

/// What the plugins are asked and have not answered: one for each player, the latest.
#[derive(Debug, Default)]
pub(crate) struct Completions {
    next: u32,
    waiting: BTreeMap<EntityId, Waiting>,
}

#[derive(Debug)]
struct Waiting {
    ticket: u32,
    plugin: String,
    /// The number of the client's request.
    id: i32,
    /// The words that need no plugin, and where the answer goes.
    found: Suggestions,
    typed: String,
}

fn starts_with(word: &str, typed: &str) -> bool {
    word.to_lowercase().starts_with(&typed.to_lowercase())
}

impl State {
    /// Completes what a player types.
    pub(crate) fn suggest(&mut self, player: EntityId, id: i32, line: &str) {
        let specs = self.specs(self.level_of(player));
        let mut found = command::suggest(&specs, &self.online_names(Some(player)), line);
        self.actions.completions.waiting.remove(&player);
        match command::completing(&specs, line) {
            Some(at) if at.asks && self.ask_plugin(player, id, line, &at, &found) => return,
            Some(at) if !at.asks => {
                let worlds = self.worlds.list();
                let fitting = worlds.into_iter().filter(|w| starts_with(w, at.typed));
                found.items.extend(fitting);
                found.items.sort();
                found.items.dedup();
            }
            _ => {}
        }
        self.send_command(player, PlayerCommand::Suggestions { id, found });
    }

    /// Asks the plugin of a command; `false` when none can answer.
    fn ask_plugin(
        &mut self,
        player: EntityId,
        id: i32,
        line: &str,
        at: &Completing<'_>,
        found: &Suggestions,
    ) -> bool {
        let matched = Invocation {
            syntax: at.syntax,
            args: BTreeMap::new(),
        };
        let Some((pattern, _)) = self.pattern_of(at.spec, &matched) else {
            return false;
        };
        let owner = self
            .manifests()
            .find(|m| m.commands.contains_key(&at.spec.name))
            .map(|m| m.id.to_string());
        let Some(plugin) = owner.filter(|_| self.watched("orewyn:player/command-suggest")) else {
            return false;
        };
        self.actions.completions.next = self.actions.completions.next.wrapping_add(1);
        let ticket = self.actions.completions.next;
        // The word replaced is the one that the client typed last.
        let length = at.typed.chars().count();
        let found = Suggestions {
            start: line.chars().count() - length,
            length,
            items: found.items.clone(),
        };
        let waiting = Waiting {
            ticket,
            plugin,
            id,
            found,
            typed: at.typed.to_owned(),
        };
        let players = &self.players;
        let waiting_now = &mut self.actions.completions.waiting;
        // A player who left takes no answer.
        waiting_now.retain(|p, _| players.values().any(|here| here == p));
        waiting_now.insert(player, waiting);
        let asked = CommandSuggest {
            ticket,
            line: line.strip_prefix('/').unwrap_or(line).to_owned(),
            pattern,
            argument: at.argument.to_owned(),
            typed: at.typed.to_owned(),
        };
        let action = ClientAction::CommandSuggest(Box::new(asked));
        self.queue_watched(player, action, &mut BTreeMap::new());
        true
    }

    /// Takes what a plugin answers to a command.
    pub(crate) fn answered(&mut self, op: Op) {
        match op {
            Op::ConsoleAnswer { console, text } => self.console_said(console, &text),
            Op::CommandResult(console, value) => self.console_result(console, value),
            Op::CommandSuccess(report) => self.report_success(*report),
            Op::Suggest {
                plugin,
                ticket,
                words,
            } => self.suggested(&plugin, ticket, &words),
            _ => {}
        }
    }

    /// Sends a player what the plugin of the command answered.
    fn suggested(&mut self, plugin: &str, ticket: u32, words: &str) {
        let mut waiting = self.actions.completions.waiting.iter();
        let Some(player) = waiting
            .find(|(_, w)| w.ticket == ticket && w.plugin == plugin)
            .map(|(p, _)| *p)
        else {
            return;
        };
        let Some(waiting) = self.actions.completions.waiting.remove(&player) else {
            return;
        };
        let mut found = waiting.found;
        let fitting = words
            .lines()
            .filter(|w| w.len() <= MAX_LENGTH && starts_with(w, &waiting.typed))
            .take(MAX_WORDS);
        let items: BTreeSet<String> = found
            .items
            .into_iter()
            .chain(fitting.map(Into::into))
            .collect();
        found.items = items.into_iter().collect();
        let id = waiting.id;
        self.send_command(player, PlayerCommand::Suggestions { id, found });
    }
}

#[allow(
    clippy::unneeded_field_pattern,
    reason = "a new field must say how it splits"
)]
impl Split for Completions {
    fn split(&mut self, part: &Part) -> Self {
        // Tickets are given only as actions are taken in, on the tick thread.
        let Self { next: _, waiting } = self;
        Self {
            next: 0,
            waiting: waiting.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        let Self { next: _, waiting } = other;
        self.waiting.join(waiting);
    }
}
