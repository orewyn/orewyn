//! The names that plugins give players in place of their account names, as others see
//! them ([ADR-3541](../../../../docs/adr/ADR-3541-a-nickname-is-the-name-that-others-get.md)).

mod split;
use std::collections::{BTreeMap, BTreeSet};

use crate::kernel::store::EntityId;

/// One nickname and the plugin that gave it.
#[derive(Debug)]
struct Nickname {
    plugin: String,
    name: String,
}

#[derive(Debug, Default)]
pub(crate) struct Nicknames {
    of: BTreeMap<EntityId, Nickname>,
    /// The players whose name changed since the last pass.
    redraw: BTreeSet<EntityId>,
}

impl Nicknames {
    pub(crate) fn get(&self, player: EntityId) -> Option<&str> {
        self.of.get(&player).map(|n| n.name.as_str())
    }

    /// Gives, changes or takes away a nickname, and says whether the name changed.
    pub(crate) fn set(&mut self, player: EntityId, new: Option<(&str, String)>) -> bool {
        let old = match new {
            Some((plugin, name)) => {
                let plugin = plugin.to_owned();
                let new = Nickname { plugin, name };
                self.of.insert(player, new)
            }
            None => self.of.remove(&player),
        };
        let changed = old.as_ref().map(|n| n.name.as_str()) != self.get(player);
        if changed {
            self.redraw.insert(player);
        }
        changed
    }

    pub(crate) fn given_by(&self, plugin: &str) -> Vec<EntityId> {
        let of = self.of.iter().filter(|(_, n)| n.plugin == plugin);
        of.map(|(&player, _)| player).collect()
    }

    /// The players who have `name`, whatever its case.
    pub(crate) fn holders(&self, name: &str) -> Vec<EntityId> {
        let of = self.of.iter();
        let of = of.filter(|(_, n)| n.name.eq_ignore_ascii_case(name));
        of.map(|(&player, _)| player).collect()
    }

    pub(crate) fn all(&self) -> impl Iterator<Item = (EntityId, &str)> {
        self.of.iter().map(|(&p, n)| (p, n.name.as_str()))
    }

    pub(crate) fn redraws(&self, player: EntityId) -> bool {
        self.redraw.contains(&player)
    }

    pub(crate) fn redrawn(&mut self) {
        self.redraw.clear();
    }
}
