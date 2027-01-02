//! What waits for the kernel: the changes that plugins asked for, and what is reserved for
//! them until a view shows it.

use std::collections::{BTreeMap, BTreeSet};

use super::owned;
use super::sent::{Signal, Waiting};
use super::share::Share;
use super::{Job, NpcKey, Op, plugin_data};

mod messages;

#[derive(Debug, Default)]
pub(super) struct Queue {
    /// The messages of players that plugins can still send on.
    recent: messages::RecentMessages,
    /// Each change with its plugin, its place among that plugin's changes and the number
    /// of the call that asked for it.
    pub(super) ops: Vec<((String, u64, u64), Op)>,
    /// How many changes each plugin ever asked for, which orders them.
    pub(super) op_seq: BTreeMap<String, u64>,
    /// Worlds that are asked for and not made yet, and whether each is a copy of a template.
    pub(super) pending: BTreeMap<String, bool>,
    /// Those that the kernel has made and no view shows yet.
    pub(super) added: BTreeMap<String, bool>,
    /// The saved worlds that are asked for.
    pub(super) saving: BTreeSet<String>,
    /// Those whose change the kernel has taken and no view shows yet.
    pub(super) saving_taken: BTreeSet<String>,
    pub(super) tickets: BTreeMap<String, u64>,
    /// The jobs of each plugin that have no answer yet.
    pub(super) jobs: BTreeMap<(String, Job), u32>,
    /// The database requests whose answer is not in the kernel's queue yet.
    pub(super) awaited: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    /// The HTTP requests that wait for a response, by number, with their plugin.
    pub(super) http: BTreeMap<u64, (String, crate::model::HttpAnswer)>,
    /// The number of the last HTTP request.
    pub(super) http_last: u64,
    /// The NPCs that each plugin has or asked for.
    pub(super) npcs: BTreeSet<NpcKey>,
    /// The chat suggestion words of each plugin, by player.
    pub(super) chat_words: super::chat_words::ChatWords,
    /// The entities that each plugin has or asked for.
    pub(super) entities: owned::Owned,
    /// What handlers have sent, by plugin.
    pub(super) sent: BTreeMap<String, Waiting>,
    /// Raised by what is queued.
    pub(super) signal: std::sync::Arc<Signal>,
    pub(super) data: plugin_data::Waiting,
    pub(super) share: Share,
}

impl Queue {
    /// A world that is asked for and that a view may not show yet: whether it is a copy.
    pub(super) fn coming(&self, id: &str) -> Option<bool> {
        self.pending.get(id).or_else(|| self.added.get(id)).copied()
    }

    /// How many such worlds there are beside those of `shown`.
    pub(super) fn coming_beside<T>(&self, shown: &BTreeMap<String, T>) -> usize {
        let added = self.added.keys().filter(|id| !shown.contains_key(*id));
        self.pending.len() + added.count()
    }

    pub(super) fn is_saving(&self, id: &str) -> bool {
        self.saving.contains(id) || self.saving_taken.contains(id)
    }

    /// How many saved worlds are on their way beside those of `shown`.
    pub(super) fn saving_beside(&self, shown: &BTreeSet<String>) -> usize {
        self.saving
            .union(&self.saving_taken)
            .filter(|id| !shown.contains(*id))
            .count()
    }
}
