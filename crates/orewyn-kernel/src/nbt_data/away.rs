//! A call on the saved data of a player who is away. The store runs it beside the ticks,
//! and its answer comes back to a later tick
//! ([ADR-3754](../../../../docs/adr/ADR-3754-plugins-read-and-change-the-data-of-players-who-are-away.md)).

use std::sync::mpsc::{Receiver, Sender, channel};

use uuid::Uuid;

use super::{NbtCall, refused};
use crate::kernel::tick::State;
use crate::kernel::worlds::Job;
use crate::model::{Applied, DataAction, HostReply, Input, compound, without};
use orewyn_model::wire::{Nbt, NbtCompound, encode_to_vec};

/// The keys that a change cannot touch.
const FIXED: [&str; 3] = ["UUID", "DataVersion", "SelectedItem"];

/// The first byte of the answer of a change that could not be made.
const REFUSED: u8 = 2;

const NEVER_HERE: &str = "no player with this UUID has been here";

/// The answers that the store's thread sends and the tick takes in.
#[derive(Debug)]
pub(crate) struct AwayAnswers {
    from_store: Receiver<Box<HostReply>>,
    to_tick: Sender<Box<HostReply>>,
}

impl Default for AwayAnswers {
    fn default() -> Self {
        let (to_tick, from_store) = channel();
        Self {
            from_store,
            to_tick,
        }
    }
}

impl AwayAnswers {
    pub(crate) fn drain(&mut self) -> impl Iterator<Item = Box<HostReply>> + '_ {
        self.from_store.try_iter()
    }
}

impl State {
    pub(super) fn away_call(&mut self, uuid: Uuid, call: NbtCall) {
        let answers = self.intake.away.to_tick.clone();
        let Some(store) = self.player_settings.store.clone() else {
            let why = "this instance keeps no player data";
            let _ = answers.send(Box::new(reply(&call, failed(&call, why))));
            return;
        };
        let plugin = call.plugin.clone();
        let edit = move |stored: Result<Option<Vec<u8>>, String>| {
            let (bytes, new) = match stored.and_then(|s| run(&call, s)) {
                Ok(done) => done,
                Err(why) => (failed(&call, &why), None),
            };
            let _ = answers.send(Box::new(reply(&call, bytes)));
            new
        };
        if let Err(why) = store.edit_away(uuid, Box::new(edit)) {
            refused(&plugin, &why);
        }
    }

    /// Takes in the answer of a call on a player who is away.
    pub(crate) fn away_answered(&mut self, reply: Box<HostReply>) {
        self.note(|| Input::AwayData(reply.clone()));
        self.worlds.end_job(&reply.plugin, Job::PlayerData);
        match reply.bytes.split_first() {
            // A change that was made has nothing to say.
            None => {}
            Some((&REFUSED, why)) => refused(&reply.plugin, &String::from_utf8_lossy(why)),
            Some(_) => self.host_reply(super::SENDER, *reply),
        }
    }
}

fn reply(call: &NbtCall, bytes: Vec<u8>) -> HostReply {
    HostReply {
        plugin: call.plugin.clone(),
        ticket: call.ticket,
        bytes,
    }
}

/// The answer of a call that could not run.
fn failed(call: &NbtCall, why: &str) -> Vec<u8> {
    let code = if call.action == DataAction::Get {
        1
    } else {
        REFUSED
    };
    [&[code], why.as_bytes()].concat()
}

/// Runs the call on the stored compound: the answer, and the compound to keep.
fn run(call: &NbtCall, stored: Option<Vec<u8>>) -> Result<(Vec<u8>, Option<Vec<u8>>), String> {
    let stored = stored.ok_or(NEVER_HERE)?;
    let data = with_selected(&stored)?;
    Ok(match call.apply(&data, &FIXED)? {
        Applied::Answer(answer) => (answer, None),
        Applied::Unchanged => (Vec::new(), None),
        // It only repeats a slot of the inventory.
        Applied::Changed(new, _) => (Vec::new(), Some(without(&new, "SelectedItem")?)),
    })
}

/// The compound with `SelectedItem`, as the data of an online player has it.
fn with_selected(stored: &[u8]) -> Result<Vec<u8>, String> {
    let mut data = compound(stored)?;
    if let Some(item) = selected(&data) {
        data.insert("SelectedItem", Nbt::Compound(item));
    }
    Ok(encode_to_vec(&data))
}

fn selected(data: &NbtCompound) -> Option<NbtCompound> {
    let slot = match data.get("SelectedItemSlot") {
        Some(&Nbt::Int(slot)) => slot,
        _ => 0,
    };
    let Some(Nbt::List(items)) = data.get("Inventory") else {
        return None;
    };
    items.items().iter().find_map(|item| match item {
        Nbt::Compound(item) if matches!(item.get("Slot"), Some(&Nbt::Byte(s)) if i32::from(s) == slot) => {
            let mut item = item.clone();
            item.remove("Slot");
            Some(item)
        }
        _ => None,
    })
}
