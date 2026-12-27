//! Toggles from the config: `"vanilla:mobs" = true`.

use std::collections::BTreeMap;

use crate::plugin::error::ManifestError;
use crate::plugin::id::PluginId;

/// The toggles of the config. A plugin with no setting follows its nearest
/// parent that has one, and is on when none has.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Toggles(BTreeMap<PluginId, bool>);

impl Toggles {
    /// Builds the toggles from config entries, in any order.
    ///
    /// # Errors
    ///
    /// Fails if a key is not a plugin ID.
    pub fn new<I, S>(entries: I) -> Result<Self, ManifestError>
    where
        I: IntoIterator<Item = (S, bool)>,
        S: AsRef<str>,
    {
        let mut map = BTreeMap::new();
        for (key, on) in entries {
            map.insert(key.as_ref().parse::<PluginId>()?, on);
        }
        Ok(Self(map))
    }

    /// Whether the plugin is on. A setting on the plugin wins over its
    /// parent's, and the nearest parent wins over a farther one.
    #[must_use]
    pub fn enabled(&self, id: &PluginId) -> bool {
        let mut at = Some(id.clone());
        while let Some(current) = at {
            if let Some(&on) = self.0.get(&current) {
                return on;
            }
            at = current.parent();
        }
        true
    }

    /// Whether the plugin is on, for a plugin that belongs to a `group` which is not the start
    /// of its own ID. A setting on the plugin or its parents wins over the group's.
    #[must_use]
    pub fn enabled_in(&self, id: &PluginId, group: &PluginId) -> bool {
        self.decided_by(id)
            .or_else(|| self.decided_by(group))
            .and_then(|key| self.0.get(&key).copied())
            .unwrap_or(true)
    }

    /// The ID of the setting that decides for `id`, if any.
    #[must_use]
    pub fn decided_by(&self, id: &PluginId) -> Option<PluginId> {
        let mut at = Some(id.clone());
        while let Some(current) = at {
            if self.0.contains_key(&current) {
                return Some(current);
            }
            at = current.parent();
        }
        None
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use super::*;

    #[test]
    fn a_group_turns_off_its_members_unless_they_say_otherwise() {
        let id: PluginId = "vanilla:nether".parse().unwrap();
        let group: PluginId = "vanilla:worldgen".parse().unwrap();
        let on = |entries: &[(&str, bool)]| {
            Toggles::new(entries.iter().copied())
                .unwrap()
                .enabled_in(&id, &group)
        };
        assert!(on(&[]));
        assert!(!on(&[("vanilla:worldgen", false)]));
        assert!(!on(&[("vanilla:nether", false)]));
        assert!(on(&[("vanilla:worldgen", false), ("vanilla:nether", true)]));
    }
}
