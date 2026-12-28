//! Which entities each plugin has, and how many, as `plugin-limits.entities` counts them
//! ([ADR-0559](../../../../docs/adr/ADR-0559-one-plugin-runs-every-mob.md)).

use std::collections::BTreeMap;

use super::{EntityKey, Worlds};

/// The entities that each plugin has or asked for, with their types, and how many each
/// plugin has, so that the limit costs no scan.
#[derive(Debug, Default)]
pub(super) struct Owned {
    pub kinds: BTreeMap<EntityKey, String>,
    counts: BTreeMap<String, usize>,
}

impl Owned {
    /// Whether the plugin may have one more.
    pub(super) fn room(&self, plugin: &str, most: usize) -> bool {
        self.counts.get(plugin).is_none_or(|&n| n < most)
    }

    pub(super) fn insert(&mut self, key: EntityKey, kind: String) {
        if self.kinds.insert(key.clone(), kind).is_none() {
            *self.counts.entry(key.plugin).or_default() += 1;
        }
    }

    pub(super) fn remove(&mut self, key: &EntityKey) {
        if self.kinds.remove(key).is_some()
            && let Some(n) = self.counts.get_mut(&key.plugin)
        {
            *n -= 1;
        }
    }

    pub(super) fn retain(&mut self, keep: impl Fn(&EntityKey) -> bool) {
        let gone: Vec<EntityKey> = self.kinds.keys().filter(|k| !keep(k)).cloned().collect();
        for key in &gone {
            self.remove(key);
        }
    }
}

impl Worlds {
    /// The most entities that one plugin has, over all worlds: the config key
    /// `plugin-limits.entities`.
    #[must_use]
    pub fn max_entities(&self) -> usize {
        self.limits.entities
    }
}
