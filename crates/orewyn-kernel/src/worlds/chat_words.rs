//! The words that plugins add to the chat suggestions of a player
//! ([ADR-3734](../../../../docs/adr/ADR-3734-plugins-add-chat-suggestion-words.md)).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_contracts::contracts::Handle;

use super::{Op, Sender, Worlds, lock_err};
use crate::kernel::due::Held;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The most words that one plugin has at one player.
const MAX_WORDS: usize = 1024;
/// The most characters of one word.
const MAX_LENGTH: usize = 64;

/// The words of each plugin, by player.
pub(super) type ChatWords = BTreeMap<EntityId, BTreeMap<String, BTreeSet<String>>>;

/// A change of the words of one plugin at one player.
#[derive(Debug, Clone, Copy)]
pub enum WordChange {
    /// Adds the words.
    Add,
    /// Takes the words away.
    Remove,
    /// Puts the words in place of those that are there.
    Set,
}

/// The words of `lines`, one a line.
fn checked(lines: &str) -> Result<BTreeSet<String>, String> {
    let mut words = BTreeSet::new();
    for word in lines.lines() {
        let spaced = word.chars().any(|c| c.is_whitespace() || c.is_control());
        if spaced || !(1..=MAX_LENGTH).contains(&word.chars().count()) {
            return Err(format!(
                "a chat word is 1 to {MAX_LENGTH} characters without spaces: {:?}",
                word.chars().take(MAX_LENGTH).collect::<String>()
            ));
        }
        words.insert(word.to_owned());
    }
    Ok(words)
}

impl Worlds {
    /// Asks to change the words of the sending plugin at a player. A call that
    /// is refused changes nothing.
    ///
    /// # Errors
    ///
    /// A stale handle, a word that is not allowed or too many words.
    pub fn chat_words(
        &self,
        by: &Sender<'_>,
        player: Handle,
        change: WordChange,
        lines: &str,
    ) -> Result<(), String> {
        let entity = self.player(player)?;
        let words = checked(lines)?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let plugins = q.chat_words.entry(entity).or_default();
        let own = plugins.entry(by.plugin.to_owned()).or_default();
        let next: BTreeSet<String> = match change {
            WordChange::Add => own.union(&words).cloned().collect(),
            WordChange::Remove => own.difference(&words).cloned().collect(),
            WordChange::Set => words,
        };
        if next.len() > MAX_WORDS {
            return Err(format!(
                "a plugin has at most {MAX_WORDS} chat words at a player, not {}",
                next.len()
            ));
        }
        if next == *own {
            return Ok(());
        }
        *own = next;
        Self::push_locked(&mut q, by, Op::ChatWords(entity));
        Ok(())
    }

    /// The words that a player has, of all plugins.
    pub(crate) fn chat_words_of(&self, player: EntityId) -> Vec<String> {
        let Ok(q) = self.queue.lock() else {
            return Vec::new();
        };
        let plugins = q.chat_words.get(&player).into_iter().flatten();
        let all: BTreeSet<&String> = plugins.flat_map(|(_, words)| words).collect();
        all.into_iter().cloned().collect()
    }

    /// Takes away the words of a player who left.
    pub(super) fn forget_chat_words(&self, player: EntityId) {
        if let Ok(mut q) = self.queue.lock() {
            q.chat_words.remove(&player);
        }
    }

    /// Takes away the words of a plugin; gives the players who had some.
    fn take_chat_words(&self, plugin: &str) -> Vec<EntityId> {
        let Ok(mut q) = self.queue.lock() else {
            return Vec::new();
        };
        let had = q.chat_words.iter_mut().filter_map(|(player, plugins)| {
            let words = plugins.remove(plugin)?;
            (!words.is_empty()).then_some(*player)
        });
        had.collect()
    }
}

impl State {
    /// Tells a client its words after a change.
    pub(crate) fn chat_words_changed(&mut self, player: EntityId) {
        if self.clients.contains_key(&player) {
            self.owe(player, Held::ChatWords);
        } else {
            self.worlds.forget_chat_words(player);
        }
    }

    /// Takes away the words of a plugin that stops running.
    pub(crate) fn drop_chat_words(&mut self, plugin: &str) {
        for player in self.worlds.take_chat_words(plugin) {
            self.chat_words_changed(player);
        }
    }
}
