//! The texts of a creative client's stack, which a plugin checks before the server takes it
//! ([ADR-3523](../../../../docs/adr/ADR-3523-plugins-check-the-texts-of-creative-items.md)).

use std::collections::{BTreeMap, VecDeque};
use std::hash::{BuildHasher, RandomState};

use crate::kernel::events::wire::PlayerAct;
use crate::kernel::split::{Part, Split};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

use super::{Acts, Intent};

pub(crate) const CREATIVE_TEXT: &str = "orewyn:player/creative-text";

/// How many stacks that left a slot are remembered for each player. A stack that is forgotten
/// is only asked about again.
const REMEMBERED: usize = 64;

/// The stacks with texts that the server had given to each player, as hashes: the keys are
/// random, so that no client can make two stacks that look the same.
#[derive(Debug, Default)]
pub(super) struct Given {
    keys: RandomState,
    players: BTreeMap<EntityId, VecDeque<u64>>,
}

impl Split for Given {
    fn split(&mut self, part: &Part) -> Self {
        let Self { keys, players } = self;
        Self {
            keys: keys.clone(),
            players: players.split(part),
        }
    }

    fn join(&mut self, other: Self) {
        // Both parts have the same keys.
        let Self { keys, players } = other;
        self.keys = keys;
        self.players.join(players);
    }
}

impl Given {
    fn key(&self, stack: &ItemStack, texts: &[String]) -> u64 {
        self.keys.hash_one((stack.kind.id, texts))
    }
}

impl Acts {
    /// Forgets what waits for a slot that the client has since set again.
    pub(crate) fn supersede(&mut self, player: EntityId, at: usize) {
        self.held.retain(|_, w| {
            let same = matches!(w.intent, Intent::Creative { at: Some(of), .. } if of == at);
            !same || w.player != player
        });
    }

    /// Forgets a player who left.
    pub(crate) fn forget(&mut self, player: EntityId) {
        self.given.players.remove(&player);
    }
}

impl State {
    /// Remembers a stack that leaves a slot, so that putting it elsewhere asks nobody.
    pub(crate) fn remember_texts(&mut self, player: EntityId, stack: &ItemStack) {
        if !self.watched(CREATIVE_TEXT) {
            return;
        }
        let texts = stack.texts();
        if texts.is_empty() {
            return;
        }
        let key = self.acts.given.key(stack, &texts);
        let keys = self.acts.given.players.entry(player).or_default();
        keys.retain(|k| *k != key);
        keys.push_back(key);
        if keys.len() > REMEMBERED {
            keys.pop_front();
        }
    }

    /// Whether the server gave the player an item with these texts, which it may still hold.
    fn gave(&mut self, player: EntityId, stack: &ItemStack, texts: &[String]) -> bool {
        let key = self.acts.given.key(stack, texts);
        let left = self.acts.given.players.get(&player);
        if left.is_some_and(|keys| keys.contains(&key)) {
            return true;
        }
        let inventory = self.inventory(player);
        inventory
            .own
            .iter()
            .chain([&inventory.cursor])
            .flatten()
            .any(|held| held.kind.id == stack.kind.id && held.texts() == texts)
    }

    /// Holds a creative stack back, for the slot `at` or to be dropped, if it has texts that
    /// are new and a plugin checks them. Returns whether it did.
    pub(crate) fn hold_for_texts(
        &mut self,
        player: EntityId,
        at: Option<usize>,
        stack: &ItemStack,
    ) -> bool {
        if !self.watched(CREATIVE_TEXT) {
            return false;
        }
        let texts = stack.texts();
        if texts.is_empty() || self.gave(player, stack, &texts) {
            return false;
        }
        let before = at.and_then(|at| self.inventory(player).own.get(at)?.clone());
        let act = PlayerAct::CreativeText {
            item: stack.kind.name.clone(),
            texts,
            dropped: at.is_none(),
        };
        let intent = Intent::Creative {
            at,
            stack: stack.clone(),
            before,
        };
        self.acts.hold(player, act, intent);
        true
    }
}
