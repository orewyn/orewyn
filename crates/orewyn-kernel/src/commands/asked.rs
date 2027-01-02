//! The command lines that plugins ask to run (`host:commands/run`): each runs as
//! `execute` runs one, and its result goes back to who asked
//! ([ADR-0567](../../../../docs/adr/ADR-0567-a-plugin-runs-a-command.md)).

mod ask;
mod later;

use std::collections::{BTreeMap, VecDeque};

use orewyn_contracts::logs::{self, Quote};
use uuid::Uuid;

use super::Source;
use crate::kernel::plugin::HostMessage;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
pub use ask::{AskKind, Asked};
pub(crate) use later::Later;

/// The sender of the message that answers a tag.
const FROM: &str = "host:commands/run";
/// The sender of the message that answers words to resolve.
const RESOLVED: &str = "host:commands/resolve";
/// The sender of the message that lists the commands of a source.
const LISTED: &str = "host:commands/list";
/// How deep a command that runs commands goes.
const MAX_DEPTH: u32 = 32;
/// The most lines that plugins run in a tick.
const MAX_RUNS: u32 = 1 << 16;
/// The level of a line that no waiting command stands behind: that of a function.
const LEVEL: u8 = 2;

/// A player of level 3 or 4 typed a command of a plugin: the plugin may run lines for them
/// at that level in the same tick.
#[derive(Debug)]
struct Grant {
    tick: u64,
    plugin: String,
    sender: Uuid,
    level: u8,
}

/// The bounds of the lines that plugins run.
#[derive(Debug, Default)]
pub(crate) struct Runs {
    depth: u32,
    tick: u64,
    count: u32,
    /// The plugin commands that each plugin's lines ran in this tick.
    pub(super) calls: BTreeMap<String, u32>,
    /// The command lists that each plugin got in this tick.
    pub(super) listed: BTreeMap<String, u32>,
    /// The answers that each plugin got in this tick.
    pub(super) answered: BTreeMap<String, u32>,
    /// The answers of each plugin over that, in the order of their lines. No line of a
    /// plugin runs while [`MAX_RUNS`] of its answers wait.
    pub(super) waiting: BTreeMap<String, VecDeque<HostMessage>>,
    grants: Vec<Grant>,
    /// The plugin whose op or command line runs now, empty for the instance. Log lines
    /// that repeat its strings are cut and limited as its own.
    pub(crate) by: String,
    /// The last thing that the source of the line that runs now was told, while its answer
    /// is wanted.
    pub(super) said: Option<String>,
}

impl Runs {
    /// The plugin whose line runs now.
    pub(super) fn asker(&self) -> Option<&str> {
        (!self.idle()).then_some(self.by.as_str())
    }

    /// Whether no line that a plugin asked for runs now.
    pub(crate) fn idle(&self) -> bool {
        self.depth == 0
    }
}

impl State {
    pub(super) fn entity_with_id(&self, id: Uuid) -> Option<EntityId> {
        let entity = || self.entities.all.iter().find(|(_, e)| e.uuid == id);
        self.players
            .get(&id)
            .copied()
            .or_else(|| entity().map(|(k, _)| *k))
    }

    /// Remembers that `by`, a player, typed the command `name` of a plugin.
    pub(super) fn grant(&mut self, name: &str, by: &Source) {
        let sender = by.player.and_then(|p| self.player_id(p));
        let plugin = self.command_plugin(name);
        let (Some(sender), Some(plugin)) = (sender, plugin) else {
            return;
        };
        let tick = self.tick;
        self.asked.grants.retain(|g| g.tick == tick);
        if by.level > LEVEL {
            self.asked.grants.push(Grant {
                tick,
                plugin,
                sender,
                level: by.level,
            });
        }
    }

    /// The level above [`LEVEL`] that the sender of `ask` gave its plugin in this tick, and
    /// that they still have.
    fn granted(&self, ask: &Asked) -> Option<u8> {
        let sender = ask.sender?;
        let player = *self.players.get(&sender)?;
        let grant = self
            .asked
            .grants
            .iter()
            .find(|g| g.tick == self.tick && g.sender == sender && g.plugin == ask.plugin)?;
        Some(grant.level.min(self.level_of(player)).max(LEVEL))
    }

    fn asked_source(&self, ask: &Asked) -> Source {
        let waits = self.consoles.level(ask);
        let most = waits.map(|(level, _)| level);
        let most = most.or_else(|| self.granted(ask)).unwrap_or(LEVEL);
        let level = ask.level.min(most);
        let player = ask.sender.and_then(|p| self.players.get(&p).copied());
        // A plugin that asks for more than the player has answers for the line itself. The
        // level that the instance issued its source with is not one that it asks for, nor is
        // that of a function whose command it runs
        // ([ADR-3597](../../../../docs/adr/ADR-3597-a-plugin-s-source-keeps-its-origin.md)).
        let [issued, carried, ..] = ask.origin.to_le_bytes();
        let raised = waits.is_none()
            && player.is_some_and(|p| {
                let own = self.level_of(p);
                level > own.max(issued) && !self.consoles.in_function(ask, own)
            });
        // What a sign or a reward gave goes with the source, up to the level of the line.
        let carried = (carried > 0).then(|| carried.min(level));
        let given = waits.and_then(|(_, given)| given).max(carried);
        let world = if self.worlds.list().contains(&ask.world) {
            ask.world.clone()
        } else {
            self.worlds.default_world().to_owned()
        };
        Source {
            level,
            given: given.max(raised.then_some(level)),
            rcon: self.consoles.rcon(ask.console, &ask.plugin),
            executor: ask.executor.and_then(|e| self.entity_with_id(e)),
            player,
            world,
            position: ask.position,
            rotation: ask.rotation,
            heard: ask.heard,
            nested: true,
            ..self.source(None)
        }
    }

    /// Runs a line for its plugin and returns its result, 0 when it failed, and the last
    /// thing that it told its source.
    fn run_line(&mut self, by: &Source, ask: &Asked) -> (i32, String) {
        let function = ask.kind == AskKind::Function;
        let outer = std::mem::replace(&mut self.asked.said, (ask.tag != 0).then(String::new));
        let before = self.functions.outcome.take();
        // The console's own command keeps what this one says.
        let keeps = by.player.is_none() && self.consoles.answer.is_none() && ask.console != 0;
        if keeps {
            self.consoles.answer = Some(String::new());
        }
        let run = |st: &mut Self| {
            // Why it did not run has been said.
            let ran = st.charge_function(1)
                && if function {
                    st.run_function(by, &ask.line)
                } else {
                    st.run_part(by, &ask.line).is_ok()
                };
            if !ran {
                st.functions.outcome = Some(0);
            }
        };
        // Only a line with a tag, or a function for a command that waits, has someone who
        // waits for what its functions return.
        let returned = if ask.tag == 0 && !function {
            run(self);
            None
        } else {
            self.returned_by(run)
        };
        self.forget_wanted_name();
        if keeps && let Some(said) = self.consoles.answer.take() {
            self.consoles.add(ask.console, &ask.plugin, &said);
        }
        let said = self.functions.outcome.take();
        if function {
            let value = returned.unwrap_or(0);
            self.consoles.result_of(ask.console, &ask.plugin, value);
        }
        let result = returned.or(said).unwrap_or(1);
        self.functions.outcome = before;
        let told = std::mem::replace(&mut self.asked.said, outer);
        (result, told.unwrap_or_default())
    }

    /// Runs one line that a plugin asked for, within the bounds.
    pub(crate) fn run_asked(&mut self, ask: &Asked) {
        let by = self.asked_source(ask);
        self.run_bounded(ask, by);
    }

    /// [`Self::run_asked`] for a source made already.
    fn run_bounded(&mut self, ask: &Asked, by: Source) {
        if self.asked.tick != self.tick {
            (self.asked.tick, self.asked.count) = (self.tick, 0);
            self.asked.calls.clear();
            self.asked.listed.clear();
        }
        let waiting = self.asked.waiting.get(&ask.plugin);
        let full = waiting.is_some_and(|w| w.len() >= MAX_RUNS as usize);
        // A sequence may be set to run more commands than a tick of lines.
        let sequence = self.functions.runner.as_ref().map_or(0, |r| r.most);
        let most = MAX_RUNS.max(u32::try_from(sequence).unwrap_or(u32::MAX));
        if self.asked.depth >= MAX_DEPTH || self.asked.count >= most || full {
            // Not answered, so that a plugin that asks again cannot go on for ever.
            if let Some(line) = logs::quote(&ask.plugin, Quote::Refusal, &ask.line) {
                tracing::warn!(
                    plugin.id = %ask.plugin,
                    minecraft.command.line = %line,
                    "commands that run commands passed their limit; a line was not run"
                );
            }
            return;
        }
        self.asked.depth += 1;
        self.asked.count += 1;
        let before = std::mem::replace(&mut self.asked.by, ask.plugin.clone());
        if ask.kind == AskKind::Resolve {
            let answer = self.resolve_words(&by, ask);
            self.answer_asked(ask, RESOLVED, answer);
        } else if ask.kind == AskKind::List {
            let answer = self.list_commands(&by, ask);
            self.answer_asked(ask, LISTED, answer);
        } else if let AskKind::Return(value) = ask.kind {
            self.return_from(value);
        } else if ask.kind == AskKind::ReturnRun {
            self.return_run(&by, ask.line.trim_start_matches('/'));
        } else {
            let (result, said) = self.run_line(&by, ask);
            if ask.tag != 0 {
                self.answer_result(ask, FROM, result, said);
            }
        }
        self.asked.by = before;
        self.asked.depth -= 1;
    }
}
