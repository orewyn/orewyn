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
        self.nearest(id).unwrap_or(true)
    }

    /// The setting of `id` or of its nearest parent that has one.
    fn nearest(&self, id: &PluginId) -> Option<bool> {
        std::iter::successors(Some(id.clone()), PluginId::parent)
            .find_map(|at| self.0.get(&at).copied())
    }
}
