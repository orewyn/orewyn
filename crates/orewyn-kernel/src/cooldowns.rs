//! The items that a player cannot use for some ticks, by cooldown group: an ender pearl, a
//! goat horn, a shield after an axe, and whatever a plugin puts on cooldown
//! ([ADR-3378](../../../docs/adr/ADR-3378-item-cooldowns-are-one-table-of-groups.md)).

use std::collections::BTreeMap;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{Hand, PlayerCommand};

/// The most groups of one player that are on cooldown at a time.
const MOST: usize = 1024;

/// The tick from which each group of a player can be used again.
#[derive(Debug, Default)]
pub(crate) struct Cooldowns(BTreeMap<String, u64>);

impl Cooldowns {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn cooling(&self, group: &str, tick: u64) -> bool {
        self.0.get(group).is_some_and(|&until| tick < until)
    }

    /// Sets the cooldown of a group from `tick` on; 0 ticks ends it. Returns whether it
    /// took: a new group past [`MOST`] does not.
    fn set(&mut self, group: &str, tick: u64, ticks: u32) -> bool {
        if ticks == 0 {
            self.0.remove(group);
            return true;
        }
        if !self.0.contains_key(group) && self.0.len() >= MOST {
            self.0.retain(|_, until| tick < *until);
            if self.0.len() >= MOST {
                return false;
            }
        }
        self.0.insert(group.to_owned(), tick + u64::from(ticks));
        true
    }

    /// The groups that are on cooldown at `tick`, with the ticks that each has left.
    fn left(&self, tick: u64) -> Vec<(String, u32)> {
        let left = self.0.iter().filter(|&(_, &until)| tick < until);
        left.map(|(group, until)| {
            let ticks = u32::try_from(until - tick).unwrap_or(u32::MAX);
            (group.clone(), ticks)
        })
        .collect()
    }
}

impl State {
    /// The cooldown group of an item: that of its `use_cooldown` component, or else its ID.
    pub(crate) fn cooldown_group(&self, stack: &ItemStack) -> String {
        let format = self.inventories.data.format.as_ref();
        let own = format
            .filter(|_| !stack.components.is_empty())
            .and_then(|f| f.cooldown_group(&stack.components));
        own.unwrap_or_else(|| stack.kind.name.clone())
    }

    /// Whether the player cannot use this item yet.
    pub(crate) fn cooling(&self, player: EntityId, stack: &ItemStack) -> bool {
        let group = self.cooldown_group(stack);
        let fighter = self.melee.fighters.get(&player);
        fighter.is_some_and(|f| f.cooldowns.cooling(&group, self.tick))
    }

    /// Whether the player cannot use yet what it holds in `hand`.
    pub(crate) fn cooling_in(&mut self, player: EntityId, hand: Hand, hotbar: u8) -> bool {
        let held = self.held_in(player, hand, hotbar);
        held.is_some_and(|stack| self.cooling(player, &stack))
    }

    /// Puts a group on cooldown for `ticks`, or ends its cooldown with 0, and tells the
    /// client, which draws it over the items.
    pub(crate) fn set_cooldown(&mut self, player: EntityId, group: &str, ticks: u32) {
        let tick = self.tick;
        if self.fighter(player).cooldowns.set(group, tick, ticks) {
            let command = PlayerCommand::Cooldown(group.to_owned(), ticks);
            self.send_command(player, command);
        }
    }

    /// The groups of a player that are on cooldown, with the ticks that each has left.
    pub(crate) fn cooldowns_of(&self, player: EntityId) -> Vec<(String, u32)> {
        let fighter = self.melee.fighters.get(&player);
        fighter.map_or_else(Vec::new, |f| f.cooldowns.left(self.tick))
    }
}

impl crate::kernel::melee::Melee {
    /// Notes those with a cooldown, of which a new tick leaves less.
    pub(crate) fn note_cooling(&mut self) {
        self.fighters.note(|f| !f.cooldowns.is_empty());
    }
}
