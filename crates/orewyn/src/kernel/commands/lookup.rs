//! A command that names a player who is away, in online mode. It asks the
//! directory, ends without a word, and runs again when the answer arrives as
//! an input of a tick, so a replay needs no network
//! ([ADR-0329](../../../../docs/adr/ADR-0329-offline-players-by-name.md)).

use crate::kernel::commands::Heard;
use std::sync::mpsc::{Receiver, TryRecvError};

use tokio::sync::oneshot;
use uuid::Uuid;

use super::{Source, builtin};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{ClientAction, Input, Lookup, ManagedPlayer, PlayerProfile, valid_name};

/// How many names are looked up at once; more are refused, so that a script
/// cannot grow the queue or flood the service.
const MAX_WAITING: usize = 8;

/// The lookups of an instance.
#[derive(Debug, Default)]
pub(crate) struct Lookups {
    next: u64,
    waiting: Vec<Waiting>,
    /// The answer for the command that runs again now, by the name it asked.
    answered: Option<(String, Lookup)>,
    /// The name that the command which runs now has to wait for.
    wanted: Option<String>,
    /// Whether the last command line started a lookup.
    started: bool,
    /// The names that answers have given, the last one last.
    known: Vec<(String, ManagedPlayer)>,
}

/// How many answers are kept.
const MAX_KNOWN: usize = 64;

impl Lookups {
    fn known(&self, name: &str) -> Option<&ManagedPlayer> {
        let mut known = self.known.iter();
        known
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, p)| p)
    }

    fn remember(&mut self, name: &str, profile: ManagedPlayer) {
        if self.known.len() >= MAX_KNOWN {
            self.known.remove(0);
        }
        self.known.push((name.to_owned(), profile));
    }

    /// Whether the command that runs now waited for a name.
    pub(super) const fn is_rerun(&self) -> bool {
        self.answered.is_some()
    }
}

/// A command line that waits.
#[derive(Debug)]
struct Waiting {
    ticket: u64,
    name: String,
    by: Option<EntityId>,
    rcon: bool,
    line: String,
    /// When the client's line arrived.
    arrival: Option<u32>,
    /// The RCON client that waits for what the line says.
    reply: Option<oneshot::Sender<String>>,
    answer: Option<Receiver<Lookup>>,
}

/// The player that a word names, when nobody online has the name.
pub(super) enum Away {
    Known(Uuid, String),
    /// The command ends now and runs again with the answer.
    Asked,
    Refused(String),
}

impl State {
    /// Tells the directory of a player who joined.
    pub(crate) fn remember_name(&self, profile: &PlayerProfile) {
        if let Some(directory) = &self.commands.directory {
            directory.seen(ManagedPlayer {
                id: profile.uuid,
                name: profile.name.clone(),
            });
        }
    }

    /// The player who is not online and has this name.
    pub(super) fn away(&mut self, name: &str) -> Away {
        if let Some(id) = self.offline_player(name) {
            return Away::Known(id, name.to_owned());
        }
        let not_online = || Away::Refused("That player is not online".to_owned());
        if self.commands.offline_id.is_some() || name.starts_with('@') {
            return not_online();
        }
        if !valid_name(name) {
            return Away::Refused("That player does not exist".to_owned());
        }
        if let Some(p) = self.lookups.known(name) {
            return Away::Known(p.id, p.name.clone());
        }
        let answered = self.lookups.answered.as_ref();
        if let Some((_, found)) = answered.filter(|(n, _)| n.eq_ignore_ascii_case(name)) {
            return match found {
                Lookup::Found(p) => Away::Known(p.id, p.name.clone()),
                Lookup::Unknown => Away::Refused("That player does not exist".to_owned()),
                Lookup::Unavailable => Away::Refused(format!(
                    "Could not look up {name}: the profile service did not answer. Try again later"
                )),
            };
        }
        if self.commands.directory.is_none() {
            return not_online();
        }
        if self.lookups.waiting.len() >= MAX_WAITING {
            return Away::Refused("Too many names are being looked up. Try again".to_owned());
        }
        self.lookups.wanted = Some(name.to_owned());
        Away::Asked
    }

    /// Drops the wish for a name of a line that was only read.
    pub(super) fn forget_wanted_name(&mut self) {
        self.lookups.wanted = None;
    }

    /// Keeps the line that just ran if it waits for a name.
    pub(super) fn wait_for_name(&mut self, by: &Source, line: &str) {
        let wanted = self.lookups.wanted.take();
        // `ponytail:` a sign's command that names a player whom no one has seen does not
        // run again after the lookup, as it would at the player's own level. Upgrade path:
        // keep the whole source with the waiting line.
        let wanted = wanted.filter(|_| by.heard != Heard::Nothing);
        self.lookups.started = wanted.is_some();
        let (Some(name), Some(directory)) = (wanted, &self.commands.directory) else {
            return;
        };
        let answer = directory.find(&name);
        self.lookups.next += 1;
        self.lookups.waiting.push(Waiting {
            ticket: self.lookups.next,
            name,
            by: by.player,
            rcon: by.rcon,
            line: line.to_owned(),
            arrival: self.actions.arrival,
            reply: None,
            answer,
        });
    }

    /// Gives the RCON client of the last line its answer, now or when the
    /// lookup of the line ends.
    pub(crate) fn answer_console(&mut self, reply: oneshot::Sender<String>, said: String) {
        match self.lookups.waiting.last_mut() {
            Some(waiting) if self.lookups.started => waiting.reply = Some(reply),
            // The console that asked may have gone.
            _ => drop(reply.send(said)),
        }
    }

    /// Takes the answers that have arrived.
    pub(crate) fn poll_lookups(&mut self) {
        let arrived: Vec<(u64, Lookup)> = self
            .lookups
            .waiting
            .iter()
            .filter_map(|w| match w.answer.as_ref()?.try_recv() {
                Ok(found) => Some((w.ticket, found)),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some((w.ticket, Lookup::Unavailable)),
            })
            .collect();
        for (ticket, found) in arrived {
            self.looked(ticket, found);
        }
    }

    /// Runs the line that waited for this answer.
    pub(crate) fn looked(&mut self, ticket: u64, found: Lookup) {
        let Some(at) = self.lookups.waiting.iter().position(|w| w.ticket == ticket) else {
            return;
        };
        let waiting = self.lookups.waiting.remove(at);
        self.note(|| Input::Looked {
            ticket,
            found: found.clone(),
        });
        if let Lookup::Found(p) = &found {
            self.lookups.remember(&waiting.name, p.clone());
        }
        self.lookups.answered = Some((waiting.name, found));
        match waiting.by {
            None => {
                let said = self.run_console(&waiting.line, waiting.rcon);
                if let Some(reply) = waiting.reply {
                    // The client that asked may have gone.
                    let _ = reply.send(said);
                }
            }
            // A player who left hears nothing and changes nothing.
            Some(p) if self.players.values().any(|e| *e == p) => {
                // What the line raises, now or again, arrived when the line did.
                self.actions.arrival = waiting.arrival;
                // The player was told why, if the line did not run.
                let ran = self.run_command(Some(p), &waiting.line);
                // A plugin hears a command from its event, which the first run could
                // not fill in: raise it again, now that the name is known.
                if ran.is_ok() && is_plugin_command(&waiting.line) {
                    let again = ClientAction::Command(waiting.line);
                    self.queue_watched(p, again, &mut std::collections::BTreeMap::new());
                }
                self.actions.arrival = None;
            }
            Some(_) => {}
        }
        self.lookups.answered = None;
    }
}

/// Whether a line names a command of a plugin.
fn is_plugin_command(line: &str) -> bool {
    let line = line.strip_prefix('/').unwrap_or(line);
    let name = line.split(' ').next().unwrap_or_default();
    !builtin::ALL.iter().any(|b| b.spec().is_called(name))
}
