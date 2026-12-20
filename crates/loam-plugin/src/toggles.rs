//! Toggles from the config: `"vanilla:mobs" = true`.

use std::collections::BTreeMap;

use crate::error::ManifestError;
use crate::id::PluginId;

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
