//! `host:nbt`: what plugins read and change of the data of entities, players and command
//! storage, as vanilla's `/data` does
//! ([ADR-0715](../../../../../docs/adr/ADR-0715-plugins-read-and-change-data-as-nbt.md)).

mod changes;
mod entity;
mod player;
mod storage;

use uuid::Uuid;

use crate::kernel::tick::State;
use crate::model::{DataAction, HostReply};
use crate::plugin::logs::{self, Quote};
use crate::wire::NbtCompound;
use crate::wire::nbt::path::NbtPath;

pub(crate) use storage::CommandStorages;

use crate::kernel::worlds::{Op, Sender, Worlds};

/// The sender of the answer of a read.
const SENDER: &str = "host:nbt";

/// Whose data a call names.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum NbtTarget {
    /// An entity or an online player.
    Entity(Uuid),
    /// A command storage.
    Storage { namespace: String, path: String },
}

/// One call of a plugin.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct NbtCall {
    pub plugin: String,
    /// The number of the answer of a read.
    pub ticket: u64,
    pub target: NbtTarget,
    pub path: NbtPath,
    pub action: DataAction,
}

impl Worlds {
    /// Queues a call for the end of the plugin calls; returns the number of its answer.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub(crate) fn queue_nbt(
        &self,
        by: &Sender<'_>,
        target: NbtTarget,
        path: NbtPath,
        action: DataAction,
    ) -> Result<u64, String> {
        let ticket = self.reply_ticket(by)?;
        let call = NbtCall {
            plugin: by.plugin.to_owned(),
            ticket,
            target,
            path,
            action,
        };
        self.push(by, Op::Nbt(Box::new(call)))?;
        Ok(ticket)
    }
}

impl State {
    /// Runs a call: a read is answered, a change that cannot be made is logged.
    pub(crate) fn nbt_call(&mut self, call: NbtCall) {
        let done = match &call.target {
            NbtTarget::Storage { namespace, path } => self.storage_data(namespace, path, &call),
            NbtTarget::Entity(uuid) => match self.players.get(uuid) {
                Some(&entity) => self.player_data_call(*uuid, entity, &call),
                None => self.entity_data_call(*uuid, &call),
            },
        };
        let bytes = match done {
            Ok(Some(answer)) => answer,
            Ok(None) => return,
            Err(why) if call.action == DataAction::Get => [&[1], why.as_bytes()].concat(),
            Err(why) => {
                if logs::admits(&call.plugin, Quote::Refusal) {
                    tracing::warn!(
                        plugin.id = %call.plugin,
                        exception.message = %logs::cut(&why),
                        "a change of data was refused"
                    );
                }
                return;
            }
        };
        let reply = HostReply {
            plugin: call.plugin,
            ticket: call.ticket,
            bytes,
        };
        self.host_reply(SENDER, reply);
    }
}

/// Whether a key at the root is orewyn's own: what plugins stored, and what only orewyn keeps.
fn is_own(key: &str) -> bool {
    key == "orewyn" || key.starts_with("orewyn:")
}

/// What a plugin sees of `data`: everything but orewyn's own keys.
fn visible(data: &NbtCompound) -> NbtCompound {
    let mut out = data.clone();
    for key in data.iter().map(|(k, _)| k).filter(|k| is_own(k)) {
        out.remove(key);
    }
    out
}

/// `call` on `data`: the answer of a read, or the changed compound with orewyn's keys and the
/// keys in `fixed` as they were; neither when a change changes nothing.
fn apply(data: &NbtCompound, call: &NbtCall, fixed: &[&str]) -> Result<Applied, String> {
    let mut seen = visible(data);
    if call.action == DataAction::Get {
        return Ok(Applied::Answer(DataAction::answer(&seen, &call.path)));
    }
    if !call.action.change(&mut seen, &call.path)? {
        return Ok(Applied::Unchanged);
    }
    for key in data.iter().map(|(k, _)| k) {
        if is_own(key) || fixed.contains(&key) {
            seen.remove(key);
            if let Some(kept) = data.get(key) {
                seen.insert(key, kept.clone());
            }
        }
    }
    Ok(Applied::Changed(seen))
}

/// What [`apply`] did.
enum Applied {
    Answer(Vec<u8>),
    Changed(NbtCompound),
    Unchanged,
}
