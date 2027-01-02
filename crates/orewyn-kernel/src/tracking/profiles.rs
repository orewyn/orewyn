//! The names and skins that plugins give players in place of their own, as others see
//! them ([ADR-3541](../../../../docs/adr/ADR-3541-a-nickname-is-the-name-that-others-get.md),
//! [ADR-3723](../../../../docs/adr/ADR-3723-plugins-change-the-skin-that-others-see.md)).

mod split;
use std::collections::{BTreeMap, BTreeSet};

use crate::kernel::store::EntityId;
use crate::model::SignedSkin;

/// What plugins gave in place of one part of a profile.
#[derive(Debug)]
struct Given<T>(BTreeMap<EntityId, (String, T)>);

impl<T> Default for Given<T> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<T: PartialEq> Given<T> {
    fn get(&self, player: EntityId) -> Option<&T> {
        self.0.get(&player).map(|(_, value)| value)
    }

    /// Gives, changes or takes away, and says whether what others see changed.
    fn set(&mut self, player: EntityId, new: Option<(&str, T)>) -> bool {
        let old = match new {
            Some((plugin, value)) => self.0.insert(player, (plugin.to_owned(), value)),
            None => self.0.remove(&player),
        };
        old.as_ref().map(|(_, value)| value) != self.get(player)
    }

    fn by(&self, plugin: &str) -> Vec<EntityId> {
        let of = self.0.iter().filter(|(_, (by, _))| by == plugin);
        of.map(|(&player, _)| player).collect()
    }
}

#[derive(Debug, Default)]
pub(crate) struct Profiles {
    nicknames: Given<String>,
    skins: Given<SignedSkin>,
    /// The players whose profile changed since the last pass.
    redraw: BTreeSet<EntityId>,
}

impl Profiles {
    pub(crate) fn nickname(&self, player: EntityId) -> Option<&str> {
        self.nicknames.get(player).map(String::as_str)
    }

    pub(crate) fn skin(&self, player: EntityId) -> Option<&SignedSkin> {
        self.skins.get(player)
    }

    /// Says whether the name changed.
    pub(crate) fn set_nickname(&mut self, player: EntityId, new: Option<(&str, String)>) -> bool {
        let changed = self.nicknames.set(player, new);
        self.redraw_if(changed, player)
    }

    /// Says whether the skin changed.
    pub(crate) fn set_skin(&mut self, player: EntityId, new: Option<(&str, SignedSkin)>) -> bool {
        let changed = self.skins.set(player, new);
        self.redraw_if(changed, player)
    }

    fn redraw_if(&mut self, changed: bool, player: EntityId) -> bool {
        if changed {
            self.redraw.insert(player);
        }
        changed
    }

    pub(crate) fn nicknames_of(&self, plugin: &str) -> Vec<EntityId> {
        self.nicknames.by(plugin)
    }

    pub(crate) fn skins_of(&self, plugin: &str) -> Vec<EntityId> {
        self.skins.by(plugin)
    }

    /// The players who have the nickname `name`, whatever its case.
    pub(crate) fn holders(&self, name: &str) -> Vec<EntityId> {
        let of = self.nicknames.0.iter();
        let of = of.filter(|(_, (_, n))| n.eq_ignore_ascii_case(name));
        of.map(|(&player, _)| player).collect()
    }

    pub(crate) fn nicknames(&self) -> impl Iterator<Item = (EntityId, &str)> {
        self.nicknames.0.iter().map(|(&p, (_, n))| (p, n.as_str()))
    }

    pub(crate) fn redraws(&self, player: EntityId) -> bool {
        self.redraw.contains(&player)
    }

    pub(crate) fn redrawn(&mut self) {
        self.redraw.clear();
    }
}
