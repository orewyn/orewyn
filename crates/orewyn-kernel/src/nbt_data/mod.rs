//! `host:nbt`: what plugins read and change of the data of entities, players and command
//! storage, as vanilla's `/data` does
//! ([ADR-0727](../../../../docs/adr/ADR-0727-plugins-read-and-change-data-as-nbt.md)).

mod boat;
mod changes;
mod entity;
mod fall;
mod placed;
mod player;
mod storage;

use uuid::Uuid;

use crate::kernel::tick::State;
use crate::model::{Applied, DataAction, HostReply, NbtPath};
use orewyn_contracts::logs::{self, Quote};

pub(crate) use storage::SharedStorages;

use crate::kernel::worlds::{Op, Sender, Worlds};

/// The sender of the answer of a read.
const SENDER: &str = "host:nbt";

/// Whose data a call names.
#[derive(Debug, Clone, PartialEq)]
pub enum NbtTarget {
    /// An entity or an online player.
    Entity(Uuid),
    /// A command storage.
    Storage {
        /// The namespace of the storage.
        namespace: String,
        /// The name of the storage in its namespace.
        path: String,
    },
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

impl NbtCall {
    /// Runs the action of the call on the data of its target.
    pub(crate) fn apply(&self, data: &[u8], fixed: &[&str]) -> Result<Applied, String> {
        let done = self.action.apply(&self.path, data, fixed);
        done.map_err(|why| why.to_string())
    }
}

impl Worlds {
    /// Queues a call for the end of the plugin calls; returns the number of its answer.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn queue_nbt(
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
